#include <fcitx-utils/keysym.h>
#include <fcitx/addonfactory.h>
#include <fcitx/candidatelist.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/inputpanel.h>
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

const char *fullWidth(fcitx::KeySym sym) {
    switch (sym) {
    case ',':
        return "，";
    case '.':
        return "．";
    case '!':
        return "！";
    case '?':
        return "？";
    case ':':
        return "：";
    case ';':
        return "；";
    case '(':
        return "（";
    case ')':
        return "）";
    case '[':
        return "「";
    case ']':
        return "」";
    case '{':
        return "『";
    case '}':
        return "』";
    case '~':
        return "〜";
    default:
        return nullptr;
    }
}

std::string take(char *value) {
    std::string result;
    if (value) {
        result = value;
        mnext_free_string(value);
    }
    return result;
}

class MnextEngine : public fcitx::InputMethodEngineV2 {
public:
    MnextEngine() {
        const char *configured = std::getenv("MNNEXT_DATA");
        const std::string base = configured ? configured : MNNEXT_DEFAULT_DATA;
        engine_ = mnext_engine_new((base + "/forms.bin").c_str(),
                                   (base + "/connection.bin").c_str(),
                                   (base + "/learning.tsv").c_str());
    }

    ~MnextEngine() override {
        clearAnalysis();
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
            }
            return;
        }

        if (eisu_) {
            const std::string text = take(mnext_eisu_character(key.sym()));
            if (!text.empty()) {
                ic->commitString(text);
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
            if (!analysis_) {
                return;
            }
            const int segment = mnext_current(analysis_);
            mnext_choose(analysis_, segment, key.sym() - '1');
            update(ic);
            event.filterAndAccept();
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
            if (!analysis_ && buffer_.empty()) {
                return;
            }
            buffer_.clear();
            clearAnalysis();
            update(ic);
            event.filterAndAccept();
            return;
        }

        if (const char *full = fullWidth(key.sym())) {
            if (analysis_) {
                commitAnalysis(ic);
            } else {
                commitText(ic);
            }
            ic->commitString(full);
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
        buffer_.clear();
        clearAnalysis();
        if (auto *ic = event.inputContext()) {
            update(ic);
        }
    }

private:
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
        const std::string text = buffer_.empty() ? "" : kana();
        buffer_.clear();
        if (!text.empty()) {
            ic->commitString(text);
        }
        update(ic);
    }

    void commitAnalysis(fcitx::InputContext *ic) {
        if (!analysis_) {
            return;
        }
        const std::string text = take(mnext_text(engine_, analysis_, profile_));
        mnext_learn(engine_, analysis_);
        clearAnalysis();
        buffer_.clear();
        ic->inputPanel().setClientPreedit(fcitx::Text());
        ic->inputPanel().setCandidateList(nullptr);
        if (!text.empty()) {
            ic->commitString(text);
        }
        ic->updatePreedit();
    }

    std::string kana() {
        return take(mnext_kana(buffer_.c_str()));
    }

    void clearAnalysis() {
        if (analysis_) {
            mnext_analysis_free(analysis_);
            analysis_ = nullptr;
        }
    }

    void update(fcitx::InputContext *ic) {
        if (!ic) {
            return;
        }
        auto &panel = ic->inputPanel();
        panel.setAuxUp(fcitx::Text(eisu_ ? "英数" : ""));
        if (!analysis_) {
            panel.setClientPreedit(fcitx::Text(buffer_.empty() ? "" : kana()));
            panel.setCandidateList(nullptr);
            ic->updatePreedit();
            ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
            return;
        }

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
                list->append<fcitx::DisplayOnlyCandidateWord>(fcitx::Text(
                    take(mnext_candidate_surface(engine_, analysis_, segment, index, profile_))));
            }
            list->setGlobalCursorIndex(mnext_choice(analysis_, segment));
            panel.setCandidateList(std::move(list));
        }
        ic->updatePreedit();
    }

    MnextEngineHandle *engine_ = nullptr;
    MnextAnalysisHandle *analysis_ = nullptr;
    std::string buffer_;
    int profile_ = kKyu;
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
