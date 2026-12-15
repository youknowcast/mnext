use std::ffi::{CStr, CString};
use std::fs;
use std::os::raw::c_char;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use mnext::analysis::Analysis;
use mnext::capi;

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
fn confirming_a_known_reading_in_katakana_adds_no_learning_row() {
    let directory = temp_dir("known");
    let learning = directory.join("learning.tsv");
    let engine = new_engine(&learning);

    let analysis = analyze(engine, "keiki");
    let segments = unsafe { capi::mnext_segment_count(analysis) };
    for segment in 0..segments {
        unsafe { capi::mnext_choose_katakana(engine, analysis, segment) };
    }
    assert_eq!(text(engine, analysis), "ケイキ");
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };

    let rows = fs::read_to_string(&learning)
        .map(|text| {
            text.lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .count()
        })
        .unwrap_or(0);
    assert_eq!(rows, 0);
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}
