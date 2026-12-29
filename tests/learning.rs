use std::ffi::{CStr, CString};
use std::fs;
use std::os::raw::c_char;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use mnext::analysis::Analysis;
use mnext::capi;
use mnext::learning::Learning;

fn temp_dir(name: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("mnext-learning-{}-{name}-{stamp}", process::id()));
    fs::create_dir_all(&path).unwrap();
    path
}

fn take(value: *mut c_char) -> String {
    if value.is_null() {
        return String::new();
    }
    let text = unsafe { CStr::from_ptr(value) }
        .to_string_lossy()
        .into_owned();
    unsafe { capi::mnext_free_string(value) };
    text
}

fn new_engine(path: &Path) -> *mut capi::Engine {
    let directory = path.parent().expect("temp data directory");
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    for name in [
        "forms.bin",
        "connection.bin",
        "chars.tsv",
        "markedness.tsv",
        "ortho.tsv",
    ] {
        let link = directory.join(name);
        if !link.exists() {
            std::os::unix::fs::symlink(source.join(name), link).expect("symlink");
        }
    }
    let forms = CString::new(directory.join("forms.bin").to_str().expect("path")).expect("cstring");
    let connection =
        CString::new(directory.join("connection.bin").to_str().expect("path")).expect("cstring");
    let learning = CString::new(path.to_str().expect("path")).expect("cstring");
    let engine = capi::mnext_engine_new(forms.as_ptr(), connection.as_ptr(), learning.as_ptr());
    assert!(!engine.is_null());
    engine
}

fn analyze(engine: *mut capi::Engine, input: &str) -> *mut Analysis {
    let input = CString::new(input).expect("cstring");
    let analysis = unsafe { capi::mnext_analyze(engine, input.as_ptr()) };
    assert!(!analysis.is_null(), "{input:?}");
    analysis
}

fn text(engine: *mut capi::Engine, analysis: *const Analysis) -> String {
    take(unsafe { capi::mnext_text(engine, analysis, 0) })
}

fn converted(engine: *mut capi::Engine, input: &str) -> String {
    let analysis = analyze(engine, input);
    let text = text(engine, analysis);
    unsafe { capi::mnext_analysis_free(analysis) };
    text
}

fn analyze_reading(engine: *mut capi::Engine, reading: &str) -> *mut Analysis {
    let reading = CString::new(reading).expect("cstring");
    let analysis = unsafe { capi::mnext_analyze_reading(engine, reading.as_ptr()) };
    assert!(!analysis.is_null(), "{reading:?}");
    analysis
}

fn analyze_single(engine: *mut capi::Engine, reading: &str) -> *mut Analysis {
    let reading = CString::new(reading).expect("cstring");
    let analysis = unsafe { capi::mnext_analyze_single(engine, reading.as_ptr()) };
    assert!(!analysis.is_null(), "{reading:?}");
    analysis
}

fn first_single(engine: *mut capi::Engine, reading: &str) -> String {
    let analysis = analyze_single(engine, reading);
    let surface = take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, 0, 1) });
    unsafe { capi::mnext_analysis_free(analysis) };
    surface
}

fn choose_single(engine: *mut capi::Engine, reading: &str, katakana: bool) {
    let analysis = analyze_single(engine, reading);
    if katakana {
        unsafe { capi::mnext_choose_katakana(engine, analysis, 0) };
    } else {
        unsafe { capi::mnext_choose_hiragana(engine, analysis, 0) };
    }
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
}

fn first(engine: *mut capi::Engine, reading: &str) -> String {
    let analysis = analyze_reading(engine, reading);
    let surface = take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, 0, 1) });
    unsafe { capi::mnext_analysis_free(analysis) };
    surface
}

fn reading_text(engine: *mut capi::Engine, reading: &str, profile: i32) -> String {
    let analysis = analyze_reading(engine, reading);
    let text = take(unsafe { capi::mnext_text(engine, analysis, profile) });
    unsafe { capi::mnext_analysis_free(analysis) };
    text
}

fn choose_target(engine: *mut capi::Engine, analysis: *mut Analysis, segment: i32, target: &str) {
    let count = unsafe { capi::mnext_candidate_count(analysis, segment) };
    let index = (0..count)
        .find(|&index| {
            take(unsafe { capi::mnext_candidate_surface(engine, analysis, segment, index, 1) })
                == target
        })
        .unwrap_or_else(|| panic!("{target} が候補にない"));
    unsafe { capi::mnext_choose(analysis, segment, index) };
}

fn commit_choice(engine: *mut capi::Engine, reading: &str, segment: i32, target: &str) {
    let analysis = analyze_reading(engine, reading);
    choose_target(engine, analysis, segment, target);
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
}

fn span_index(analysis: *mut Analysis, span: &str) -> i32 {
    let segments = unsafe { capi::mnext_segment_count(analysis) };
    (0..segments)
        .find(|&segment| take(unsafe { capi::mnext_segment_reading(analysis, segment) }) == span)
        .unwrap_or_else(|| panic!("{span} の文節が無い"))
}

fn first_of(engine: *mut capi::Engine, reading: &str, span: &str) -> String {
    let analysis = analyze_reading(engine, reading);
    let segment = span_index(analysis, span);
    let surface = take(unsafe { capi::mnext_candidate_surface(engine, analysis, segment, 0, 1) });
    unsafe { capi::mnext_analysis_free(analysis) };
    surface
}

fn commit_span_choice(engine: *mut capi::Engine, reading: &str, span: &str, target: &str) {
    let analysis = analyze_reading(engine, reading);
    let segment = span_index(analysis, span);
    choose_target(engine, analysis, segment, target);
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
}

fn confirm_last_candidate(engine: *mut capi::Engine, input: &str) -> String {
    let analysis = analyze(engine, input);
    let last = unsafe { capi::mnext_candidate_count(analysis, 0) } - 1;
    unsafe { capi::mnext_choose(analysis, 0, last) };
    assert_eq!(unsafe { capi::mnext_choice(analysis, 0) }, last);
    let text = text(engine, analysis);
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
    text
}

#[test]
fn a_confirmed_unknown_word_is_learned_immediately_and_after_reloading() {
    let directory = temp_dir("unknown");
    let learning = directory.join("learning.tsv");
    let mut engine = new_engine(&learning);

    let reading = CString::new("にゃんご").expect("cstring");
    let analysis = unsafe { capi::mnext_analyze_single(engine, reading.as_ptr()) };
    assert!(!analysis.is_null());
    unsafe { capi::mnext_choose_katakana(engine, analysis, 0) };
    let surface = take(unsafe { capi::mnext_surface(engine, analysis, 0, 0) });
    assert_eq!(surface, "ニャンゴ");
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };

    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("にゃんご\tニャンゴ\t1"), "{saved}");

    let analysis = analyze(engine, "nyango");
    assert_eq!(text(engine, analysis), "ニャンゴ");
    let first = take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, 0, 0) });
    assert_eq!(first, "ニャンゴ");
    unsafe { capi::mnext_analysis_free(analysis) };

    let analysis = analyze(engine, "nyangogairu");
    assert_eq!(text(engine, analysis), "ニャンゴがゐる");
    unsafe { capi::mnext_analysis_free(analysis) };
    unsafe { capi::mnext_engine_free(engine) };

    engine = new_engine(&learning);
    let analysis = analyze(engine, "nyango");
    assert_eq!(text(engine, analysis), "ニャンゴ");
    unsafe { capi::mnext_analysis_free(analysis) };
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_whole_katakana_candidate_is_learned_as_one_word() {
    let directory = temp_dir("whole");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);

    assert_eq!(confirm_last_candidate(engine, "nyango"), "ニャンゴ");
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert_eq!(saved, "# reading\tmodern\tcount\nにゃんご\tニャンゴ\t1\n");
    assert_eq!(converted(engine, "nyango"), "ニャンゴ");
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_long_katakana_choice_wins_from_the_second_confirmation() {
    let directory = temp_dir("twice");
    let learning = directory.join("learning.tsv");
    let mut engine = new_engine(&learning);
    let input = "midorinokuruma";
    let before = converted(engine, input);

    assert_eq!(confirm_last_candidate(engine, input), "ミドリノクルマ");
    assert_eq!(converted(engine, input), before);
    unsafe { capi::mnext_engine_free(engine) };
    engine = new_engine(&learning);
    assert_eq!(converted(engine, input), before);

    assert_eq!(confirm_last_candidate(engine, input), "ミドリノクルマ");
    assert_eq!(converted(engine, input), "ミドリノクルマ");
    unsafe { capi::mnext_engine_free(engine) };
    engine = new_engine(&learning);
    assert_eq!(converted(engine, input), "ミドリノクルマ");
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_wrong_katakana_choice_does_not_beat_kyouha() {
    let directory = temp_dir("kyouha");
    let learning = directory.join("learning.tsv");
    let mut engine = new_engine(&learning);

    let reading = CString::new("きょうは").expect("cstring");
    let analysis = unsafe { capi::mnext_analyze_single(engine, reading.as_ptr()) };
    assert!(!analysis.is_null());
    unsafe { capi::mnext_choose_katakana(engine, analysis, 0) };
    let surface = take(unsafe { capi::mnext_surface(engine, analysis, 0, 0) });
    assert_eq!(surface, "キョウハ");
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("きょうは\tキョウハ\t1"), "{saved}");

    let analysis = analyze(engine, "kyouha");
    assert_eq!(text(engine, analysis), "けふは");
    unsafe { capi::mnext_analysis_free(analysis) };
    unsafe { capi::mnext_engine_free(engine) };

    engine = new_engine(&learning);
    let analysis = analyze(engine, "kyouha");
    assert_eq!(text(engine, analysis), "けふは");
    unsafe { capi::mnext_analysis_free(analysis) };
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_known_kana_word_is_learned_when_confirmed_three_times() {
    let directory = temp_dir("known-kana");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);

    for _ in 0..3 {
        let analysis = analyze(engine, "nyanko");
        unsafe { capi::mnext_choose_katakana(engine, analysis, 0) };
        let surface = take(unsafe { capi::mnext_surface(engine, analysis, 0, 0) });
        assert_eq!(surface, "ニャンコ");
        unsafe { capi::mnext_learn(engine, analysis) };
        unsafe { capi::mnext_analysis_free(analysis) };
    }
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("にゃんこ\tニャンコ\t3"), "{saved}");

    let analysis = analyze(engine, "nyanko");
    assert_eq!(text(engine, analysis), "ニャンコ");
    unsafe { capi::mnext_analysis_free(analysis) };
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_katakana_choice_without_a_dictionary_headword_does_not_win_once() {
    for (input, reading) in [("kaigi", "かいぎ"), ("tabemono", "たべもの")] {
        let directory = temp_dir(input);
        let learning = directory.join("learning.tsv");
        let engine = new_engine(&learning);

        let before = analyze(engine, input);
        let before_text = text(engine, before);
        unsafe { capi::mnext_analysis_free(before) };

        let analysis = analyze(engine, input);
        let segments = unsafe { capi::mnext_segment_count(analysis) };
        for segment in 0..segments {
            unsafe { capi::mnext_choose_katakana(engine, analysis, segment) };
        }
        unsafe { capi::mnext_learn(engine, analysis) };
        unsafe { capi::mnext_analysis_free(analysis) };
        let saved = fs::read_to_string(&learning).expect("learning.tsv");
        assert!(saved.contains(reading), "{reading}: {saved}");

        let after = analyze(engine, input);
        assert_eq!(text(engine, after), before_text, "{reading}");
        unsafe { capi::mnext_analysis_free(after) };
        unsafe { capi::mnext_engine_free(engine) };
        fs::remove_dir_all(&directory).unwrap();
    }
}

#[test]
fn a_reshaped_candidate_wins_even_with_zero_cost_words() {
    for (reading, target) in [("きかん", "機関"), ("かてい", "課程"), ("しよう", "仕様")]
    {
        let directory = temp_dir(target);
        let learning = directory.join("learning.tsv");
        let engine = new_engine(&learning);
        assert_ne!(first(engine, reading), target);
        commit_choice(engine, reading, 0, target);
        assert_eq!(first(engine, reading), target, "{reading}");
        unsafe { capi::mnext_engine_free(engine) };
        fs::remove_dir_all(&directory).unwrap();
    }
}

#[test]
fn a_reshaped_candidate_wins_after_three_confirmations_of_the_head() {
    let directory = temp_dir("three");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);
    let head = first(engine, "きかん");
    for _ in 0..3 {
        commit_choice(engine, "きかん", 0, &head);
    }
    commit_choice(engine, "きかん", 0, "機関");
    assert_eq!(first(engine, "きかん"), "機関");
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn returning_to_the_original_head_survives_reloading() {
    let directory = temp_dir("restore");
    let learning = directory.join("learning.tsv");
    let mut engine = new_engine(&learning);
    assert_eq!(first(engine, "きかん"), "期間");
    commit_choice(engine, "きかん", 0, "機関");
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("きかん\t期間\t=機関"), "{saved}");

    unsafe { capi::mnext_engine_free(engine) };
    engine = new_engine(&learning);
    assert_eq!(first(engine, "きかん"), "機関");
    commit_choice(engine, "きかん", 0, "期間");
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("きかん\t期間\t=期間"), "{saved}");

    unsafe { capi::mnext_engine_free(engine) };
    engine = new_engine(&learning);
    assert_eq!(first(engine, "きかん"), "期間");
    commit_choice(engine, "きかん", 0, "機関");
    assert_eq!(first(engine, "きかん"), "機関");
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_three_column_learning_file_is_still_loaded() {
    let directory = temp_dir("legacy");
    let learning = directory.join("learning.tsv");
    fs::write(
        &learning,
        "# reading\tmodern\tcount\nにゃんこ\tニャンコ\t3\n",
    )
    .unwrap();
    let engine = new_engine(&learning);
    assert_eq!(first(engine, "にゃんこ"), "ニャンコ");
    commit_choice(engine, "きかん", 0, "機関");
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("にゃんこ\tニャンコ\t3"), "{saved}");
    assert!(saved.contains("きかん\t期間\t=機関"), "{saved}");
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_reshaped_segment_leaves_other_segments_unchanged() {
    let directory = temp_dir("sentence");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);
    let reading = "きかんがながい";
    let before = analyze_reading(engine, reading);
    let segments = unsafe { capi::mnext_segment_count(before) };
    let spans: Vec<String> = (0..segments)
        .map(|segment| take(unsafe { capi::mnext_segment_reading(before, segment) }))
        .collect();
    let candidates = |analysis: *mut Analysis| -> Vec<Vec<String>> {
        (0..segments)
            .map(|segment| {
                let count = unsafe { capi::mnext_candidate_count(analysis, segment) };
                (0..count)
                    .map(|index| {
                        take(unsafe {
                            capi::mnext_candidate_surface(engine, analysis, segment, index, 1)
                        })
                    })
                    .collect()
            })
            .collect()
    };
    let before_candidates = candidates(before);
    choose_target(engine, before, 0, "機関");
    unsafe { capi::mnext_learn(engine, before) };
    unsafe { capi::mnext_analysis_free(before) };

    let after = analyze_reading(engine, reading);
    assert_eq!(unsafe { capi::mnext_segment_count(after) }, segments);
    let after_spans: Vec<String> = (0..segments)
        .map(|segment| take(unsafe { capi::mnext_segment_reading(after, segment) }))
        .collect();
    assert_eq!(after_spans, spans);
    let after_candidates = candidates(after);
    assert_eq!(after_candidates[0][0], "機関");
    assert_eq!(after_candidates[1..], before_candidates[1..]);
    unsafe { capi::mnext_analysis_free(after) };
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn single_conversion_and_resizing_apply_corrections() {
    let directory = temp_dir("resize");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);

    let reading = CString::new("きかん").expect("cstring");
    let analysis = unsafe { capi::mnext_analyze_single(engine, reading.as_ptr()) };
    assert!(!analysis.is_null());
    choose_target(engine, analysis, 0, "機関");
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
    let analysis = unsafe { capi::mnext_analyze_single(engine, reading.as_ptr()) };
    let surface = take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, 0, 1) });
    assert_eq!(surface, "機関");
    unsafe { capi::mnext_analysis_free(analysis) };

    let reading = "きょうとうきょう";
    let analysis = analyze_reading(engine, reading);
    unsafe { capi::mnext_resize(engine, analysis, 1) };
    choose_target(engine, analysis, 0, "教徒");
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
    assert_eq!(first(engine, "きょうと"), "教徒");

    let analysis = analyze_reading(engine, reading);
    unsafe { capi::mnext_resize(engine, analysis, 1) };
    let surface = take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, 0, 1) });
    assert_eq!(surface, "教徒");
    unsafe { capi::mnext_analysis_free(analysis) };

    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn plain_kana_choices_are_not_corrections_but_symbols_are() {
    let directory = temp_dir("kana-symbol");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);
    let before = first(engine, "かいぎ");

    let analysis = analyze_reading(engine, "かいぎ");
    unsafe { capi::mnext_choose_hiragana(engine, analysis, 0) };
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
    assert_eq!(first(engine, "かいぎ"), before);

    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();

    let directory = temp_dir("katakana-symbol");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);
    let before = first(engine, "かいぎ");

    let analysis = analyze_reading(engine, "かいぎ");
    unsafe { capi::mnext_choose_katakana(engine, analysis, 0) };
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
    assert_eq!(first(engine, "かいぎ"), before);

    let analysis = analyze_reading(engine, ",");
    choose_target(engine, analysis, 0, ",");
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
    assert_eq!(first(engine, ","), ",");

    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_stronger_context_keeps_the_original_head() {
    let directory = temp_dir("limit");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);

    commit_choice(engine, "しよう", 0, "仕様");
    assert_eq!(first(engine, "しよう"), "仕様");
    assert_eq!(first_of(engine, "しようを", "しよう"), "仕様");
    assert_eq!(first_of(engine, "しようが", "しよう"), "仕様");
    assert_eq!(first_of(engine, "しようする", "しよう"), "使用");
    assert_eq!(first_of(engine, "しようした", "しよう"), "使用");
    assert_eq!(first_of(engine, "しようできる", "しよう"), "使用");
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn selecting_in_a_stronger_context_raises_the_limit_and_restores_everywhere() {
    let directory = temp_dir("limit-raise");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);

    commit_choice(engine, "しよう", 0, "仕様");
    assert_eq!(first_of(engine, "しようする", "しよう"), "使用");
    commit_span_choice(engine, "しようする", "しよう", "仕様");
    assert_eq!(first_of(engine, "しようする", "しよう"), "仕様");
    assert_eq!(first_of(engine, "しようした", "しよう"), "仕様");
    assert_eq!(first(engine, "しよう"), "仕様");

    commit_span_choice(engine, "しようする", "しよう", "使用");
    for reading in ["しよう", "しようが", "しようした", "しようする"] {
        assert_eq!(first_of(engine, reading, "しよう"), "使用", "{reading}");
    }
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("しよう\t使用\t=使用\n"), "{saved}");

    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_limited_correction_survives_reloading() {
    let directory = temp_dir("limit-reload");
    let learning = directory.join("learning.tsv");
    let mut engine = new_engine(&learning);

    commit_span_choice(engine, "しようした", "しよう", "仕様");
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("しよう\t使用\t=仕様\t"), "{saved}");
    assert_eq!(first_of(engine, "しようする", "しよう"), "使用");
    assert_eq!(first_of(engine, "しようした", "しよう"), "仕様");

    unsafe { capi::mnext_engine_free(engine) };
    engine = new_engine(&learning);
    assert_eq!(first_of(engine, "しよう", "しよう"), "仕様");
    assert_eq!(first_of(engine, "しようした", "しよう"), "仕様");
    assert_eq!(first_of(engine, "しようする", "しよう"), "使用");
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_correction_line_without_a_limit_always_applies() {
    let directory = temp_dir("limit-absent");
    let learning = directory.join("learning.tsv");
    fs::write(
        &learning,
        "しよう\t使用\t=仕様\nいがい\t以外\t=意外\tnot-a-number\n",
    )
    .unwrap();
    let engine = new_engine(&learning);
    assert_eq!(first_of(engine, "しようする", "しよう"), "仕様");
    assert_eq!(first_of(engine, "しようした", "しよう"), "仕様");
    assert_eq!(first_of(engine, "それいがい", "いがい"), "意外");
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn plain_kana_wins_from_the_second_choice_and_returns() {
    for (target, hiragana) in [("かいぎ", true), ("カイギ", false)] {
        let directory = temp_dir(target);
        let learning = directory.join("learning.tsv");
        let engine = new_engine(&learning);
        let before = first(engine, "かいぎ");
        assert_ne!(before, target);

        for _ in 0..2 {
            let analysis = analyze_reading(engine, "かいぎ");
            if hiragana {
                unsafe { capi::mnext_choose_hiragana(engine, analysis, 0) };
            } else {
                unsafe { capi::mnext_choose_katakana(engine, analysis, 0) };
            }
            unsafe { capi::mnext_learn(engine, analysis) };
            unsafe { capi::mnext_analysis_free(analysis) };
        }
        assert_eq!(first(engine, "かいぎ"), target);

        commit_choice(engine, "かいぎ", 0, &before);
        assert_eq!(first(engine, "かいぎ"), before);

        unsafe { capi::mnext_engine_free(engine) };
        fs::remove_dir_all(&directory).unwrap();
    }
}

#[test]
fn plain_kana_in_a_one_character_segment_does_not_change_other_sentences() {
    let directory = temp_dir("one-char");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);
    let before_other = first_of(engine, "それはなに", "は");
    let before_this = first_of(engine, "これは", "は");

    for _ in 0..2 {
        commit_span_choice(engine, "これは", "は", "ハ");
    }
    assert_eq!(first_of(engine, "これは", "は"), before_this);
    assert_eq!(first_of(engine, "それはなに", "は"), before_other);
    assert_eq!(first_of(engine, "わたしはいく", "は"), before_other);

    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_dictionary_kana_word_wins_from_the_next_conversion() {
    let directory = temp_dir("dictionary-kana");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);
    let before = first(engine, "ねこ");
    assert_ne!(before, "ネコ");
    commit_choice(engine, "ねこ", 0, "ネコ");
    assert_eq!(first(engine, "ねこ"), "ネコ");
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn resizing_applies_corrections_to_both_segments() {
    let directory = temp_dir("resize-both");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);
    let reading = "にほんごにゅうりょく";

    let analysis = analyze_reading(engine, reading);
    unsafe { capi::mnext_resize(engine, analysis, -1) };
    assert_eq!(span_index(analysis, "にほん"), 0);
    assert_eq!(span_index(analysis, "ごにゅうりょく"), 1);
    let left_before = take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, 0, 1) });
    let right_before = take(unsafe { capi::mnext_candidate_surface(engine, analysis, 1, 0, 1) });
    assert_ne!(left_before, "二本");
    assert_ne!(right_before, "御入力");
    choose_target(engine, analysis, 0, "二本");
    choose_target(engine, analysis, 1, "御入力");
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };

    let analysis = analyze_reading(engine, reading);
    unsafe { capi::mnext_resize(engine, analysis, -1) };
    let left = take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, 0, 1) });
    let right = take(unsafe { capi::mnext_candidate_surface(engine, analysis, 1, 0, 1) });
    assert_eq!(left, "二本");
    assert_eq!(right, "御入力");
    unsafe { capi::mnext_analysis_free(analysis) };
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_correction_made_after_resizing_comes_back_with_the_same_resize() {
    for (index, (reading, at, delta, span, target)) in [
        ("きょうはいしゃにいく", 1, 3, "きょう", "きょう"),
        ("しんぶんいち", 0, -2, "しん", "真"),
        ("きょうはくるまでまつ", 2, -1, "くる", "来る"),
    ]
    .into_iter()
    .enumerate()
    {
        let directory = temp_dir(&format!("resize-beside-{index}"));
        let learning = directory.join("learning.tsv");
        let engine = new_engine(&learning);
        let resized = || {
            let analysis = analyze_reading(engine, reading);
            unsafe { capi::mnext_shift(analysis, at) };
            unsafe { capi::mnext_resize(engine, analysis, delta) };
            analysis
        };

        let analysis = resized();
        let segment = span_index(analysis, span);
        let before =
            take(unsafe { capi::mnext_candidate_surface(engine, analysis, segment, 0, 1) });
        assert_ne!(before, target, "{reading}");
        choose_target(engine, analysis, segment, target);
        unsafe { capi::mnext_learn(engine, analysis) };
        unsafe { capi::mnext_analysis_free(analysis) };

        let analysis = resized();
        let after = take(unsafe { capi::mnext_candidate_surface(engine, analysis, segment, 0, 1) });
        assert_eq!(after, target, "{reading}");
        unsafe { capi::mnext_analysis_free(analysis) };
        unsafe { capi::mnext_engine_free(engine) };
        fs::remove_dir_all(&directory).unwrap();
    }
}

#[test]
fn a_dictionary_candidate_chosen_once_comes_first_with_the_same_operations() {
    let directory = temp_dir("repeat");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);
    let resizes: [&[(i32, i32)]; 7] = [
        &[],
        &[(0, -1)],
        &[(0, 1)],
        &[(0, -2)],
        &[(1, -1)],
        &[(1, 1)],
        &[(1, 3)],
    ];
    let mut checked = 0;
    for reading in [
        "きょうはいしゃにいく",
        "しんぶんいち",
        "にほんごにゅうりょく",
        "しようするまえに",
        "きかんがながい",
        "それいがい",
    ] {
        for resize in resizes {
            let open = || {
                let analysis = analyze_reading(engine, reading);
                let mut at = 0;
                for &(target, delta) in resize {
                    unsafe { capi::mnext_shift(analysis, target - at) };
                    at = target;
                    unsafe { capi::mnext_resize(engine, analysis, delta) };
                }
                analysis
            };
            let surface = |analysis: *mut Analysis, segment: i32, candidate: i32| {
                take(unsafe {
                    capi::mnext_candidate_surface(engine, analysis, segment, candidate, 1)
                })
            };
            let analysis = open();
            let segments = unsafe { capi::mnext_segment_count(analysis) };
            unsafe { capi::mnext_analysis_free(analysis) };
            for segment in 0..segments {
                for candidate in 1..4 {
                    let analysis = open();
                    let known = unsafe { &*analysis }
                        .candidates
                        .get(segment as usize)
                        .and_then(|list| list.get(candidate as usize))
                        .is_some_and(|word| word.index().is_some());
                    let span = take(unsafe { capi::mnext_segment_reading(analysis, segment) });
                    let target = surface(analysis, segment, candidate);
                    if !known || target == surface(analysis, segment, 0) {
                        unsafe { capi::mnext_analysis_free(analysis) };
                        continue;
                    }
                    unsafe { capi::mnext_choose(analysis, segment, candidate) };
                    unsafe { capi::mnext_learn(engine, analysis) };
                    unsafe { capi::mnext_analysis_free(analysis) };

                    let analysis = open();
                    let place = format!("{reading} {resize:?} {span}");
                    assert_eq!(
                        take(unsafe { capi::mnext_segment_reading(analysis, segment) }),
                        span,
                        "{place}"
                    );
                    assert_eq!(surface(analysis, segment, 0), target, "{place}");
                    unsafe { capi::mnext_analysis_free(analysis) };
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 100, "{checked}");
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_long_kana_word_does_not_reach_stronger_sentences() {
    let directory = temp_dir("long-kana");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);
    let strong = "しんちんたいしゃする";
    let before = reading_text(engine, strong, 1);

    for _ in 0..2 {
        let analysis = analyze_reading(engine, "しんちんたいしゃ");
        unsafe { capi::mnext_choose_katakana(engine, analysis, 0) };
        unsafe { capi::mnext_learn(engine, analysis) };
        unsafe { capi::mnext_analysis_free(analysis) };
    }
    assert_eq!(first(engine, "しんちんたいしゃ"), "シンチンタイシャ");
    assert_eq!(reading_text(engine, strong, 1), before);

    commit_choice(engine, "しんちんたいしゃ", 0, "新陳代謝");
    assert_eq!(first(engine, "しんちんたいしゃ"), "新陳代謝");
    let analysis = analyze_reading(engine, "しんちんたいしゃ");
    unsafe { capi::mnext_choose_katakana(engine, analysis, 0) };
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
    assert_eq!(first(engine, "しんちんたいしゃ"), "シンチンタイシャ");
    assert_eq!(reading_text(engine, strong, 1), before);

    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn same_reading_segments_keep_the_wider_limit() {
    for (index, reading) in [
        "しようするまえにしようをもうしこむ",
        "しようをもうしこむまえにしようする",
    ]
    .into_iter()
    .enumerate()
    {
        let directory = temp_dir(&format!("same-reading-{index}"));
        let learning = directory.join("learning.tsv");
        let mut engine = new_engine(&learning);
        let analysis = analyze_reading(engine, reading);
        let segments = unsafe { capi::mnext_segment_count(analysis) };
        let positions: Vec<i32> = (0..segments)
            .filter(|&segment| {
                take(unsafe { capi::mnext_segment_reading(analysis, segment) }) == "しよう"
            })
            .collect();
        assert_eq!(positions.len(), 2);
        for &position in &positions {
            let before =
                take(unsafe { capi::mnext_candidate_surface(engine, analysis, position, 0, 1) });
            assert_ne!(before, "試用");
        }
        for &position in &positions {
            choose_target(engine, analysis, position, "試用");
        }
        unsafe { capi::mnext_learn(engine, analysis) };
        unsafe { capi::mnext_analysis_free(analysis) };

        let analysis = analyze_reading(engine, reading);
        for &position in &positions {
            let head =
                take(unsafe { capi::mnext_candidate_surface(engine, analysis, position, 0, 1) });
            assert_eq!(head, "試用", "{reading}");
        }
        unsafe { capi::mnext_analysis_free(analysis) };

        unsafe { capi::mnext_engine_free(engine) };
        engine = new_engine(&learning);
        let analysis = analyze_reading(engine, reading);
        for &position in &positions {
            let head =
                take(unsafe { capi::mnext_candidate_surface(engine, analysis, position, 0, 1) });
            assert_eq!(head, "試用", "{reading}");
        }
        unsafe { capi::mnext_analysis_free(analysis) };
        unsafe { capi::mnext_engine_free(engine) };
        fs::remove_dir_all(&directory).unwrap();
    }
}

#[test]
fn learned_hiragana_stays_first_after_reloading() {
    for reading in ["もふもふ", "みどりのくるま"] {
        let directory = temp_dir(reading);
        let learning = directory.join("learning.tsv");
        let mut engine = new_engine(&learning);
        for _ in 0..3 {
            choose_single(engine, reading, true);
        }
        for _ in 0..2 {
            choose_single(engine, reading, false);
        }
        assert_eq!(first_single(engine, reading), reading);

        unsafe { capi::mnext_engine_free(engine) };
        engine = new_engine(&learning);
        assert_eq!(first_single(engine, reading), reading);
        unsafe { capi::mnext_engine_free(engine) };
        fs::remove_dir_all(&directory).unwrap();
    }
}

#[test]
fn learned_katakana_stays_first_after_reloading() {
    for (reading, katakana) in [
        ("もふもふ", "モフモフ"),
        ("みどりのくるま", "ミドリノクルマ"),
    ] {
        let directory = temp_dir(reading);
        let learning = directory.join("learning.tsv");
        let mut engine = new_engine(&learning);
        for _ in 0..3 {
            choose_single(engine, reading, false);
        }
        for _ in 0..2 {
            choose_single(engine, reading, true);
        }
        assert_eq!(first_single(engine, reading), katakana);

        unsafe { capi::mnext_engine_free(engine) };
        engine = new_engine(&learning);
        assert_eq!(first_single(engine, reading), katakana);
        unsafe { capi::mnext_engine_free(engine) };
        fs::remove_dir_all(&directory).unwrap();
    }
}

#[test]
fn one_confirmation_each_puts_hiragana_first_after_reloading() {
    let reading = "もふもふ";
    for (index, kata_first) in [true, false].into_iter().enumerate() {
        let directory = temp_dir(&format!("one-each-{index}"));
        let learning = directory.join("learning.tsv");
        let mut engine = new_engine(&learning);
        choose_single(engine, reading, kata_first);
        choose_single(engine, reading, !kata_first);
        assert_eq!(first_single(engine, reading), reading);

        unsafe { capi::mnext_engine_free(engine) };
        engine = new_engine(&learning);
        assert_eq!(first_single(engine, reading), reading);
        unsafe { capi::mnext_engine_free(engine) };
        fs::remove_dir_all(&directory).unwrap();
    }
}

#[test]
fn pairs_come_back_in_the_same_order_every_time() {
    let mut learning = Learning::in_memory();
    for reading in ["わに", "いぬ", "ねこ", "かめ", "とり", "あり"] {
        learning.record(reading, reading);
    }
    let readings: Vec<&str> = learning.words().map(|(reading, _, _)| reading).collect();
    assert_eq!(readings, ["あり", "いぬ", "かめ", "とり", "ねこ", "わに"]);
}
