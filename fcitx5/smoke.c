#include <stdio.h>

#include "mnext.h"

static void show_text(MnextEngineHandle *engine, MnextAnalysisHandle *analysis,
                      const char *label) {
    char *text = mnext_text(engine, analysis, 0);
    printf("%s %s\n", label, text ? text : "(null)");
    mnext_free_string(text);
}

int main(void) {
    MnextEngineHandle *engine = mnext_engine_new(
        "data/forms.bin", "data/connection.bin", "/tmp/opencode/learning.tsv");
    if (!engine) {
        fprintf(stderr, "engine を作れない\n");
        return 1;
    }

    for (int profile = 0; profile < 3; profile++) {
        char *text = mnext_convert(engine, "souiubenkaihairanai", profile);
        printf("%d %s\n", profile, text ? text : "(null)");
        mnext_free_string(text);
    }

    MnextAnalysisHandle *analysis = mnext_analyze(engine, "いった");
    if (!analysis) {
        fprintf(stderr, "解析できない\n");
        return 1;
    }
    printf("segments %d\n", mnext_segment_count(analysis));
    show_text(engine, analysis, "default");

    for (int index = 0; index < mnext_candidate_count(analysis, 0); index++) {
        char *surface = mnext_candidate_surface(engine, analysis, 0, index, 0);
        if (surface && mnext_segment_count(analysis) > 0) {
            printf("  cand %d %s\n", index, surface);
        }
        mnext_free_string(surface);
    }

    mnext_choose(engine, analysis, 0, 3);
    show_text(engine, analysis, "chosen");

    mnext_analysis_free(analysis);

    MnextAnalysisHandle *single = mnext_analyze_single(engine, "にゃんご");
    if (!single) {
        fprintf(stderr, "1 文節に解析できない\n");
        return 1;
    }
    mnext_choose_katakana(engine, single, 0);
    show_text(engine, single, "katakana");
    mnext_choose_hiragana(engine, single, 0);
    show_text(engine, single, "hiragana");
    mnext_analysis_free(single);

    mnext_engine_free(engine);
    return 0;
}
