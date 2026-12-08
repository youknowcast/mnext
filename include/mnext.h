#ifndef MNNEXT_H
#define MNNEXT_H

#ifdef __cplusplus
extern "C" {
#endif

typedef struct MnextEngineHandle MnextEngineHandle;
typedef struct MnextAnalysisHandle MnextAnalysisHandle;

MnextEngineHandle *mnext_engine_new(const char *forms, const char *connection,
                                    const char *learning);
void mnext_engine_free(MnextEngineHandle *engine);
char *mnext_kana(const char *input);
char *mnext_eisu_character(unsigned int key);
char *mnext_convert(MnextEngineHandle *engine, const char *input, int profile);

MnextAnalysisHandle *mnext_analyze(MnextEngineHandle *engine, const char *input);
MnextAnalysisHandle *mnext_analyze_reading(MnextEngineHandle *engine,
                                           const char *reading);
void mnext_analysis_free(MnextAnalysisHandle *analysis);
int mnext_segment_count(const MnextAnalysisHandle *analysis);
int mnext_candidate_count(const MnextAnalysisHandle *analysis, int segment);
int mnext_choice(const MnextAnalysisHandle *analysis, int segment);
int mnext_current(const MnextAnalysisHandle *analysis);
void mnext_choose(MnextAnalysisHandle *analysis, int segment, int candidate);
void mnext_cycle(MnextAnalysisHandle *analysis, int segment);
void mnext_shift(MnextAnalysisHandle *analysis, int delta);
void mnext_resize(MnextEngineHandle *engine, MnextAnalysisHandle *analysis,
                  int delta);
char *mnext_surface(const MnextEngineHandle *engine,
                    const MnextAnalysisHandle *analysis, int segment, int profile);
char *mnext_segment_reading(const MnextAnalysisHandle *analysis, int segment);
char *mnext_remaining_reading(const MnextAnalysisHandle *analysis);
char *mnext_text_through(const MnextEngineHandle *engine,
                         const MnextAnalysisHandle *analysis, int profile);
char *mnext_candidate_surface(const MnextEngineHandle *engine,
                              const MnextAnalysisHandle *analysis, int segment,
                              int candidate, int profile);
char *mnext_text(const MnextEngineHandle *engine,
                 const MnextAnalysisHandle *analysis, int profile);
void mnext_learn(MnextEngineHandle *engine, const MnextAnalysisHandle *analysis);
void mnext_learn_through(MnextEngineHandle *engine,
                         const MnextAnalysisHandle *analysis, int segment);

void mnext_free_string(char *value);

#ifdef __cplusplus
}
#endif

#endif
