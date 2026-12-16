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

fn data_file(name: &str) -> CString {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    CString::new(directory.join(name).to_str().expect("path")).expect("cstring")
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
    let learning = CString::new(path.to_str().expect("path")).expect("cstring");
    let engine = capi::mnext_engine_new(
        data_file("forms.bin").as_ptr(),
        data_file("connection.bin").as_ptr(),
        learning.as_ptr(),
    );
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
fn pairs_come_back_in_the_same_order_every_time() {
    let mut learning = Learning::in_memory();
    for reading in ["わに", "いぬ", "ねこ", "かめ", "とり", "あり"] {
        learning.record(reading, reading);
    }
    let readings: Vec<&str> = learning.words().map(|(reading, _, _)| reading).collect();
    assert_eq!(readings, ["あり", "いぬ", "かめ", "とり", "ねこ", "わに"]);
}
