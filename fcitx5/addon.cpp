#include <fcitx-utils/keysym.h>
#include <fcitx/addonfactory.h>
#include <fcitx/candidatelist.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/inputpanel.h>
#include <fcitx/surroundingtext.h>
#include <fcitx/text.h>
#include <fcitx/userinterface.h>

#include <cstdlib>
#include <memory>
#include <string>

#include "mnext.h"

namespace {

constexpr int kKyu = 0;
constexpr int kGendai = 1;
constexpr int kMaruya = 2;

constexpr const char *kProfileLabels[] = {"旧", "現", "丸"};

std::string auxText(int profile, bool eisu) {
    std::string text = kProfileLabels[profile];
    if (eisu) {
        text += " 英数";
    }
    return text;
}

std::string take(char *value) {
    std::string result;
    if (value) {
        result = value;
        mnext_free_string(value);
    }
    return result;
}

size_t utf8Length(const std::string &value) {
    size_t count = 0;
    for (unsigned char byte : value) {
        if ((byte & 0xC0) != 0x80) {
            ++count;
        }
    }
    return count;
}

std::string utf8Prefix(const std::string &value, size_t characters) {
    size_t bytes = 0;
    size_t count = 0;
    while (bytes < value.size() && count < characters) {
        const unsigned char byte = static_cast<unsigned char>(value[bytes]);
        size_t width = 1;
        if ((byte & 0xE0) == 0xC0) {
            width = 2;
        } else if ((byte & 0xF0) == 0xE0) {
            width = 3;
        } else if ((byte & 0xF8) == 0xF0) {
            width = 4;
        }
        if (bytes + width > value.size()) {
            width = value.size() - bytes;
        }
        bytes += width;
        ++count;
    }
    return value.substr(0, bytes);
}

class MnextEngine : public fcitx::InputMethodEngineV2 {
public:
    MnextEngine() {
        const char *configured = std::getenv("MNNEXT_DATA");
        const std::string base = configured ? configured : MNNEXT_DEFAULT_DATA;
        const std::string config = base + "/config.tsv";
        profile_ = mnext_config_profile(config.c_str());
        punctuation_ = mnext_config_punctuation(config.c_str());
        spacing_ = mnext_config_spacing(config.c_str()) != 0;
        engine_ = mnext_engine_new((base + "/forms.bin").c_str(),
                                   (base + "/connection.bin").c_str(),
                                   (base + "/learning.tsv").c_str());
    }

    ~MnextEngine() override {
        clearAnalysis();
        clearPredictions();
        if (engine_) {
            mnext_engine_free(engine_);
        }
    }

    void keyEvent(const fcitx::InputMethodEntry &, fcitx::KeyEvent &event) override {
        if (event.isRelease() || !engine_) {
            return;
        }
        auto *ic = event.inputContext();
        const fcitx::Key key = event.key();
        const fcitx::KeyStates states = key.states();
        const bool modified = states.test(fcitx::KeyState::Ctrl) ||
                              states.test(fcitx::KeyState::Alt) ||
                              states.test(fcitx::KeyState::Super);

        if (key.sym() == FcitxKey_Eisu_toggle) {
            toggleEisu(ic);
            event.filterAndAccept();
            return;
        }

        if (modified) {
            if (states.test(fcitx::KeyState::Ctrl) && states.test(fcitx::KeyState::Alt)) {
                if (key.sym() == '1') {
                    setProfile(kGendai, ic);
                    event.filterAndAccept();
                } else if (key.sym() == '2') {
                    setProfile(kMaruya, ic);
                    event.filterAndAccept();
                } else if (key.sym() == '3') {
                    setProfile(kKyu, ic);
                    event.filterAndAccept();
                } else if (key.sym() == 'e' || key.sym() == 'E') {
                    toggleEisu(ic);
                    event.filterAndAccept();
                }
                return;
            }
            if (states.test(fcitx::KeyState::Ctrl) &&
                !states.test(fcitx::KeyState::Alt) &&
                !states.test(fcitx::KeyState::Super)) {
                if (key.sym() == FcitxKey_Return) {
                    if (analysis_) {
                        partialCommit(ic);
                        event.filterAndAccept();
                    }
                    return;
                }
                if (key.sym() == FcitxKey_BackSpace) {
                    if (reconverting_ || tryReconvert(ic)) {
                        event.filterAndAccept();
                    }
                    return;
                }
            }
            return;
        }

        if (eisu_) {
            const std::string text = take(mnext_eisu_character(key.sym()));
            if (!text.empty()) {
                ic->commitString(applySpacing(ic, text));
                event.filterAndAccept();
            }
            return;
        }

        if (key.sym() == FcitxKey_space) {
            if (!analysis_) {
                if (buffer_.empty()) {
                    return;
                }
                analysis_ = mnext_analyze(engine_, buffer_.c_str());
                if (analysis_) {
                    update(ic);
                }
                event.filterAndAccept();
                return;
            }
            mnext_cycle(analysis_, mnext_current(analysis_));
            update(ic);
            event.filterAndAccept();
            return;
        }

        if (key.sym() == FcitxKey_Up || key.sym() == FcitxKey_Down) {
            if (!analysis_) {
                return;
            }
            const int segment = mnext_current(analysis_);
            const int count = mnext_candidate_count(analysis_, segment);
            if (count <= 1) {
                return;
            }
            int choice = mnext_choice(analysis_, segment);
            choice += key.sym() == FcitxKey_Down ? 1 : -1;
            choice = (choice + count) % count;
            mnext_choose(analysis_, segment, choice);
            update(ic);
            event.filterAndAccept();
            return;
        }

        if (key.sym() == FcitxKey_Left || key.sym() == FcitxKey_Right) {
            if (!analysis_) {
                return;
            }
            const int delta = key.sym() == FcitxKey_Right ? 1 : -1;
            if (states.test(fcitx::KeyState::Shift)) {
                mnext_resize(engine_, analysis_, delta);
            } else {
                mnext_shift(analysis_, delta);
            }
            update(ic);
            event.filterAndAccept();
            return;
        }

        if (key.sym() == FcitxKey_Tab) {
            if (!analysis_) {
                return;
            }
            mnext_shift(analysis_, states.test(fcitx::KeyState::Shift) ? -1 : 1);
            update(ic);
            event.filterAndAccept();
            return;
        }

        if (key.sym() >= '1' && key.sym() <= '9') {
            if (analysis_) {
                const int segment = mnext_current(analysis_);
                mnext_choose(analysis_, segment, key.sym() - '1');
                update(ic);
                event.filterAndAccept();
                return;
            }
            if (predictions_) {
                const int candidate = static_cast<int>(key.sym() - '1');
                if (candidate < mnext_prediction_count(predictions_)) {
                    selectPrediction(ic, candidate);
                    event.filterAndAccept();
                }
            }
            return;
        }

        if (key.sym() == FcitxKey_Return) {
            if (analysis_) {
                commitAnalysis(ic);
                event.filterAndAccept();
                return;
            }
            if (!buffer_.empty()) {
                commitText(ic);
                event.filterAndAccept();
            }
            return;
        }

        if (key.sym() == FcitxKey_BackSpace) {
            if (reconverting_) {
                restoreReconversion(ic);
                update(ic);
                event.filterAndAccept();
                return;
            }
            if (!analysis_ && buffer_.empty()) {
                return;
            }
            clearAnalysis();
            if (!buffer_.empty()) {
                buffer_.pop_back();
            }
            update(ic);
            event.filterAndAccept();
            return;
        }

        if (key.sym() == FcitxKey_Escape) {
            if (reconverting_) {
                restoreReconversion(ic);
                update(ic);
                event.filterAndAccept();
                return;
            }
            if (!analysis_ && buffer_.empty()) {
                return;
            }
            buffer_.clear();
            clearAnalysis();
            update(ic);
            event.filterAndAccept();
            return;
        }

        if (key.sym() >= '!' && key.sym() <= '~') {
            if (analysis_) {
                commitAnalysis(ic);
            }
            buffer_.push_back(static_cast<char>(key.sym()));
            update(ic);
            event.filterAndAccept();
        }
    }

    void activate(const fcitx::InputMethodEntry &, fcitx::InputContextEvent &event) override {
        if (auto *ic = event.inputContext()) {
            update(ic);
        }
    }

    void reset(const fcitx::InputMethodEntry &, fcitx::InputContextEvent &event) override {
        auto *ic = event.inputContext();
        if (reconverting_) {
            restoreReconversion(ic);
        }
        buffer_.clear();
        clearAnalysis();
        if (ic) {
            update(ic);
        }
    }

private:
    class MnextCandidateWord : public fcitx::CandidateWord {
    public:
        MnextCandidateWord(MnextEngine *engine, int candidate, fcitx::Text text)
            : fcitx::CandidateWord(std::move(text)), engine_(engine),
              candidate_(candidate) {}

        void select(fcitx::InputContext *ic) const override {
            engine_->selectCandidate(ic, candidate_);
        }

    private:
        MnextEngine *engine_;
        int candidate_;
    };

    class MnextPredictionWord : public fcitx::CandidateWord {
    public:
        MnextPredictionWord(MnextEngine *engine, int candidate, fcitx::Text text)
            : fcitx::CandidateWord(std::move(text)), engine_(engine),
              candidate_(candidate) {}

        void select(fcitx::InputContext *ic) const override {
            engine_->selectPrediction(ic, candidate_);
        }

    private:
        MnextEngine *engine_;
        int candidate_;
    };

    void selectCandidate(fcitx::InputContext *ic, int candidate) {
        if (!analysis_) {
            return;
        }
        mnext_choose(analysis_, mnext_current(analysis_), candidate);
        update(ic);
    }

    void selectPrediction(fcitx::InputContext *ic, int candidate) {
        if (!predictions_) {
            return;
        }
        const std::string reading =
            take(mnext_prediction_reading(predictions_, candidate));
        const std::string surface = take(
            mnext_prediction_commit(engine_, predictions_, candidate, profile_));
        clearPredictions();
        buffer_.clear();
        if (!surface.empty()) {
            lastReading_ = reading;
            lastSurface_ = surface;
            ic->commitString(applySpacing(ic, surface));
        }
        update(ic);
    }

    void setProfile(int profile, fcitx::InputContext *ic) {
        profile_ = profile;
        update(ic);
    }

    void toggleEisu(fcitx::InputContext *ic) {
        if (analysis_) {
            commitAnalysis(ic);
        } else if (!buffer_.empty()) {
            commitText(ic);
        }
        eisu_ = !eisu_;
        update(ic);
    }

    void commitText(fcitx::InputContext *ic) {
        std::string text;
        if (!buffer_.empty()) {
            const std::string kanaText = kana();
            text = take(mnext_full_width(kanaText.c_str(), punctuation_));
        }
        buffer_.clear();
        if (!text.empty()) {
            lastReading_ = text;
            lastSurface_ = text;
            ic->commitString(applySpacing(ic, text));
        }
        update(ic);
    }

    void commitAnalysis(fcitx::InputContext *ic) {
        if (!analysis_) {
            return;
        }
        const int segments = mnext_segment_count(analysis_);
        if (segments > 0) {
            remember(segments - 1);
        }
        const std::string text = take(mnext_text(engine_, analysis_, profile_));
        mnext_learn(engine_, analysis_);
        clearAnalysis();
        buffer_.clear();
        reconverting_ = false;
        ic->inputPanel().setClientPreedit(fcitx::Text());
        ic->inputPanel().setCandidateList(nullptr);
        if (!text.empty()) {
            ic->commitString(applySpacing(ic, text));
        }
        ic->updatePreedit();
    }

    void partialCommit(fcitx::InputContext *ic) {
        if (!analysis_) {
            return;
        }
        const int current = mnext_current(analysis_);
        const std::string prefix =
            take(mnext_text_through(engine_, analysis_, profile_));
        remember(current);
        const std::string remaining = take(mnext_remaining_reading(analysis_));
        mnext_learn_through(engine_, analysis_, current);
        clearAnalysis();
        buffer_.clear();
        reconverting_ = false;
        if (!prefix.empty()) {
            ic->commitString(applySpacing(ic, prefix));
        }
        if (!remaining.empty()) {
            analysis_ = mnext_analyze_reading(engine_, remaining.c_str());
            if (!analysis_) {
                buffer_ = remaining;
            }
        }
        update(ic);
    }

    bool tryReconvert(fcitx::InputContext *ic) {
        if (analysis_ || !buffer_.empty() || reconverting_) {
            return false;
        }
        if (lastReading_.empty() || lastSurface_.empty()) {
            return false;
        }
        const fcitx::SurroundingText &surrounding = ic->surroundingText();
        if (!surrounding.isValid()) {
            return false;
        }
        const std::string &text = surrounding.text();
        const unsigned int cursor = surrounding.cursor();
        if (cursor == 0 || cursor != surrounding.anchor() ||
            cursor > utf8Length(text)) {
            return false;
        }
        const std::string before = utf8Prefix(text, cursor);
        const std::string spaced = lastSurface_ + " ";
        size_t remove = 0;
        if (before.size() >= spaced.size() &&
            before.compare(before.size() - spaced.size(), spaced.size(), spaced) == 0) {
            remove = utf8Length(spaced);
        } else if (before.size() >= lastSurface_.size() &&
                   before.compare(before.size() - lastSurface_.size(),
                                  lastSurface_.size(), lastSurface_) == 0) {
            remove = utf8Length(lastSurface_);
        } else {
            return false;
        }
        analysis_ = mnext_analyze_reading(engine_, lastReading_.c_str());
        if (!analysis_) {
            return false;
        }
        reconverting_ = true;
        const int length = static_cast<int>(remove);
        ic->deleteSurroundingText(-length, static_cast<unsigned int>(length));
        update(ic);
        return true;
    }

    void restoreReconversion(fcitx::InputContext *ic) {
        if (!reconverting_) {
            return;
        }
        reconverting_ = false;
        const std::string text = lastSurface_;
        clearAnalysis();
        buffer_.clear();
        if (ic && !text.empty()) {
            ic->commitString(applySpacing(ic, text));
        }
    }

    void remember(int segment) {
        if (!analysis_ || segment < 0) {
            return;
        }
        lastReading_ = take(mnext_segment_reading(analysis_, segment));
        lastSurface_ = take(mnext_surface(engine_, analysis_, segment, profile_));
    }

    std::string kana() {
        return take(mnext_kana(buffer_.c_str()));
    }

    std::string applySpacing(fcitx::InputContext *ic, const std::string &text) {
        if (!spacing_ || text.empty()) {
            return text;
        }
        const fcitx::SurroundingText &surrounding = ic->surroundingText();
        if (!surrounding.isValid()) {
            return text;
        }
        const std::string &whole = surrounding.text();
        const unsigned int cursor = surrounding.cursor();
        if (cursor != surrounding.anchor() || cursor > utf8Length(whole)) {
            return text;
        }
        const std::string before = utf8Prefix(whole, cursor);
        const std::string after = whole.substr(before.size());
        return take(mnext_spacing(text.c_str(), before.c_str(), after.c_str()));
    }

    void clearAnalysis() {
        if (analysis_) {
            mnext_analysis_free(analysis_);
            analysis_ = nullptr;
        }
    }

    void clearPredictions() {
        if (predictions_) {
            mnext_predictions_free(predictions_);
            predictions_ = nullptr;
        }
    }

    void update(fcitx::InputContext *ic) {
        if (!ic) {
            return;
        }
        auto &panel = ic->inputPanel();
        panel.setAuxUp(fcitx::Text(auxText(profile_, eisu_)));
        if (!analysis_) {
            panel.setClientPreedit(fcitx::Text(buffer_.empty() ? "" : kana()));
            clearPredictions();
            if (!buffer_.empty()) {
                predictions_ = mnext_predict(engine_, buffer_.c_str());
            }
            if (!predictions_) {
                panel.setCandidateList(nullptr);
            } else {
                auto list = std::make_unique<fcitx::CommonCandidateList>();
                list->setLayoutHint(fcitx::CandidateLayoutHint::Vertical);
                list->setPageSize(9);
                const int count = mnext_prediction_count(predictions_);
                for (int index = 0; index < count; index++) {
                    list->append<MnextPredictionWord>(
                        this, index,
                        fcitx::Text(take(mnext_prediction_surface(
                            engine_, predictions_, index, profile_))));
                }
                list->setGlobalCursorIndex(0);
                panel.setCandidateList(std::move(list));
            }
            ic->updatePreedit();
            ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
            return;
        }
        clearPredictions();

        fcitx::Text text;
        const int current = mnext_current(analysis_);
        const int segments = mnext_segment_count(analysis_);
        for (int index = 0; index < segments; index++) {
            std::string surface =
                take(mnext_surface(engine_, analysis_, index, profile_));
            if (index == current) {
                text.append(surface, fcitx::TextFormatFlag::Underline);
            } else {
                text.append(surface);
            }
        }
        panel.setClientPreedit(text);

        const int segment = mnext_current(analysis_);
        const int count = mnext_candidate_count(analysis_, segment);
        if (count <= 1) {
            panel.setCandidateList(nullptr);
        } else {
            auto list = std::make_unique<fcitx::CommonCandidateList>();
            list->setLayoutHint(fcitx::CandidateLayoutHint::Vertical);
            list->setPageSize(9);
            for (int index = 0; index < count; index++) {
                list->append<MnextCandidateWord>(
                    this, index,
                    fcitx::Text(take(mnext_candidate_surface(engine_, analysis_,
                                                             segment, index,
                                                             profile_))));
            }
            const int choice = mnext_choice(analysis_, segment);
            list->setGlobalCursorIndex(choice);
            list->setPage(choice / list->pageSize());
            panel.setCandidateList(std::move(list));
        }
        ic->updatePreedit();
    }

    MnextEngineHandle *engine_ = nullptr;
    MnextAnalysisHandle *analysis_ = nullptr;
    MnextPredictionHandle *predictions_ = nullptr;
    std::string buffer_;
    std::string lastReading_;
    std::string lastSurface_;
    bool reconverting_ = false;
    int profile_ = kKyu;
    int punctuation_ = 0;
    bool spacing_ = true;
    bool eisu_ = false;
};

class MnextEngineFactory : public fcitx::AddonFactory {
public:
    fcitx::AddonInstance *create(fcitx::AddonManager *) override {
        return new MnextEngine;
    }
};

} // namespace

FCITX_ADDON_FACTORY(MnextEngineFactory);
