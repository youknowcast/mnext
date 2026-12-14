use std::ffi::{CStr, CString};
use std::path::PathBuf;
use std::sync::OnceLock;

use mnext::capi;
use mnext::convert::NoPreference;
use mnext::learning::Learning;
use mnext::lexicon::Lexicon;
use mnext::predict::{predict, LIMIT};
use mnext::profile::Profile;

fn lexicon() -> &'static Lexicon {
    static LEXICON: OnceLock<Lexicon> = OnceLock::new();
    LEXICON.get_or_init(|| {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        Lexicon::load_without_user_words(
            &directory.join("forms.bin"),
            mnext::markedness::Projection::default(),
        )
        .expect("forms.bin")
    })
}

fn data_file(name: &str) -> CString {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    CString::new(directory.join(name).to_str().expect("path")).expect("cstring")
}

fn take(value: *mut std::os::raw::c_char) -> String {
    if value.is_null() {
        return String::new();
    }
    let text = unsafe { CStr::from_ptr(value) }
        .to_string_lossy()
        .into_owned();
    unsafe { capi::mnext_free_string(value) };
    text
}

#[test]
fn predictions_match_the_reading_prefix() {
    let items = predict(lexicon(), "とう", &NoPreference, LIMIT);
    assert!(!items.is_empty());
    assert!(items.len() <= LIMIT);
    for item in &items {
        assert!(
            item.reading.starts_with("とう"),
            "先頭一致でない: {}",
            item.reading
        );
    }
    assert!(items.iter().any(|item| item.modern == "東京"));
}

#[test]
fn predictions_come_in_cost_order_and_stop_at_nine() {
    let items = predict(lexicon(), "こうた", &NoPreference, LIMIT);
    assert_eq!(items.len(), LIMIT);
    let costs: Vec<u32> = items
        .iter()
        .map(|item| lexicon().entry(item.index).cost)
        .collect();
    assert!(costs.windows(2).all(|pair| pair[0] <= pair[1]), "{costs:?}");
}

#[test]
fn learning_promotes_a_prediction() {
    let lexicon = lexicon();
    let plain = predict(lexicon, "こうた", &NoPreference, LIMIT);
    assert_ne!(plain[0].modern, "古歌");

    let mut learning = Learning::in_memory();
    for _ in 0..3 {
        learning.record("こうた", "古歌");
    }
    let learned = predict(lexicon, "こうた", &learning, LIMIT);
    assert_eq!(learned[0].modern, "古歌");
}

#[test]
fn choosing_a_prediction_commits_its_surface_and_learns() {
    let learning_path =
        std::env::temp_dir().join(format!("mnext-prediction-{}.tsv", std::process::id()));
    let _ = std::fs::remove_file(&learning_path);
    let learning = CString::new(learning_path.to_str().expect("path")).expect("cstring");

    let engine = unsafe {
        capi::mnext_engine_new(
            data_file("forms.bin").as_ptr(),
            data_file("connection.bin").as_ptr(),
            learning.as_ptr(),
        )
    };
    assert!(!engine.is_null());

    let input = CString::new("tou").expect("cstring");
    let predictions = unsafe { capi::mnext_predict(engine, input.as_ptr()) };
    assert!(!predictions.is_null());
    assert_eq!(
        unsafe { capi::mnext_prediction_count(predictions) },
        LIMIT as i32
    );

    let index = 2;
    let reading = take(unsafe { capi::mnext_prediction_reading(predictions, index) });
    let surface = take(unsafe { capi::mnext_prediction_commit(engine, predictions, index, 0) });

    let expected = &predict(lexicon(), "とう", &NoPreference, LIMIT)[index as usize];
    assert_eq!(reading, expected.reading);
    assert_eq!(surface, lexicon().surface(expected.index, Profile::Kyu));
    let saved = std::fs::read_to_string(&learning_path).expect("learning.tsv");
    assert!(
        saved.contains(&format!("{}\t{}\t", expected.reading, expected.modern)),
        "{saved}"
    );

    unsafe {
        capi::mnext_predictions_free(predictions);
        capi::mnext_engine_free(engine);
    }
    let _ = std::fs::remove_file(&learning_path);
}
