#![allow(clippy::missing_safety_doc)]

use crate::analysis::{
    analyze, analyze_input, analyze_single, selected_reading, Analysis, KanaStyle,
};
use crate::config::Config;
use crate::connection::Connection;
use crate::convert::Word;
use crate::eisu;
use crate::learning::{self, Learning};
use crate::lexicon::Lexicon;
use crate::predict;
use crate::profile::Profile;
use crate::romaji;
use crate::symbols::{self, Punctuation};
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_uint};
use std::path::Path;
use std::ptr::null_mut;

pub struct Engine {
    lexicon: Lexicon,
    connection: Connection,
    learning: Learning,
}

pub struct Predictions {
    items: Vec<predict::Prediction>,
}

fn text(value: *const c_char) -> Option<String> {
    if value.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .ok()
        .map(str::to_string)
}

fn profile_of(value: i32) -> Profile {
    Profile::from_code(value)
}

fn into_c(value: String) -> *mut c_char {
    CString::new(value)
        .map(CString::into_raw)
        .unwrap_or(null_mut())
}

fn into_analysis(engine: &Engine, reading: &str) -> *mut Analysis {
    match analyze(
        &engine.lexicon,
        reading,
        &engine.connection,
        &engine.learning,
    ) {
        Some(analysis) => Box::into_raw(Box::new(analysis)),
        None => null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn mnext_engine_new(
    forms: *const c_char,
    connection: *const c_char,
    learning: *const c_char,
) -> *mut Engine {
    let (Some(forms), Some(connection), Some(learning)) =
        (text(forms), text(connection), text(learning))
    else {
        return null_mut();
    };
    let (Ok(mut lexicon), Ok(connection)) = (
        Lexicon::load(Path::new(&forms)),
        Connection::load(Path::new(&connection)),
    ) else {
        return null_mut();
    };
    let learning = Learning::load(learning.into());
    for (reading, modern) in learning.pairs() {
        if learning::qualifies(&lexicon, reading, modern) {
            lexicon.add_learned(reading, modern);
        }
    }
    Box::into_raw(Box::new(Engine {
        lexicon,
        connection,
        learning,
    }))
}

#[no_mangle]
pub unsafe extern "C" fn mnext_engine_free(engine: *mut Engine) {
    if !engine.is_null() {
        drop(Box::from_raw(engine));
    }
}

#[no_mangle]
pub extern "C" fn mnext_kana(input: *const c_char) -> *mut c_char {
    let Some(input) = text(input) else {
        return null_mut();
    };
    into_c(romaji::to_kana(&input))
}

#[no_mangle]
pub unsafe extern "C" fn mnext_reading(engine: *const Engine, input: *const c_char) -> *mut c_char {
    let Some(input) = text(input) else {
        return null_mut();
    };
    if engine.is_null() {
        return into_c(romaji::to_kana(&input));
    }
    let engine = &*engine;
    let reading = selected_reading(
        &engine.lexicon,
        &input,
        &engine.connection,
        &engine.learning,
    )
    .map(|state| state.reading)
    .unwrap_or_else(|| romaji::to_kana(&input));
    into_c(reading)
}

#[no_mangle]
pub extern "C" fn mnext_full_width(input: *const c_char, punctuation: i32) -> *mut c_char {
    let Some(input) = text(input) else {
        return null_mut();
    };
    into_c(symbols::full_width_text(
        &input,
        Punctuation::from_code(punctuation),
    ))
}

#[no_mangle]
pub extern "C" fn mnext_config_profile(path: *const c_char) -> i32 {
    let Some(path) = text(path) else {
        return Profile::Kyu.code();
    };
    Config::load(Path::new(&path)).profile.code()
}

#[no_mangle]
pub extern "C" fn mnext_config_punctuation(path: *const c_char) -> i32 {
    let Some(path) = text(path) else {
        return Punctuation::CommaPeriod.code();
    };
    Config::load(Path::new(&path)).punctuation.code()
}

#[no_mangle]
pub extern "C" fn mnext_config_spacing(path: *const c_char) -> i32 {
    let Some(path) = text(path) else {
        return 1;
    };
    if Config::load(Path::new(&path)).spacing {
        1
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn mnext_spacing(
    value: *const c_char,
    before: *const c_char,
    after: *const c_char,
) -> *mut c_char {
    let Some(value) = text(value) else {
        return null_mut();
    };
    let before = text(before).unwrap_or_default();
    let after = text(after).unwrap_or_default();
    into_c(crate::spacing::commit(&value, &before, &after))
}

#[no_mangle]
pub extern "C" fn mnext_eisu_character(key: c_uint) -> *mut c_char {
    match eisu::character(key) {
        Some(value) => into_c(value.to_string()),
        None => null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn mnext_convert(
    engine: *mut Engine,
    input: *const c_char,
    profile: i32,
) -> *mut c_char {
    if engine.is_null() {
        return null_mut();
    }
    let Some(input) = text(input) else {
        return null_mut();
    };
    let engine = &*engine;
    let Some(analysis) = analyze_input(
        &engine.lexicon,
        &input,
        &engine.connection,
        &engine.learning,
    ) else {
        return null_mut();
    };
    into_c(analysis.text(&engine.lexicon, profile_of(profile)))
}

#[no_mangle]
pub unsafe extern "C" fn mnext_analyze(engine: *mut Engine, input: *const c_char) -> *mut Analysis {
    if engine.is_null() {
        return null_mut();
    }
    let Some(input) = text(input) else {
        return null_mut();
    };
    let engine = &*engine;
    match analyze_input(
        &engine.lexicon,
        &input,
        &engine.connection,
        &engine.learning,
    ) {
        Some(analysis) => Box::into_raw(Box::new(analysis)),
        None => null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn mnext_analyze_reading(
    engine: *mut Engine,
    reading: *const c_char,
) -> *mut Analysis {
    if engine.is_null() {
        return null_mut();
    }
    let Some(reading) = text(reading) else {
        return null_mut();
    };
    into_analysis(&*engine, &reading)
}

#[no_mangle]
pub unsafe extern "C" fn mnext_analyze_single(
    engine: *mut Engine,
    reading: *const c_char,
) -> *mut Analysis {
    if engine.is_null() {
        return null_mut();
    }
    let Some(reading) = text(reading) else {
        return null_mut();
    };
    let engine = &*engine;
    match analyze_single(
        &engine.lexicon,
        &reading,
        &engine.connection,
        &engine.learning,
    ) {
        Some(analysis) => Box::into_raw(Box::new(analysis)),
        None => null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn mnext_choose_hiragana(
    engine: *const Engine,
    analysis: *mut Analysis,
    segment: i32,
) {
    choose_kana(engine, analysis, segment, KanaStyle::Hiragana);
}

#[no_mangle]
pub unsafe extern "C" fn mnext_choose_katakana(
    engine: *const Engine,
    analysis: *mut Analysis,
    segment: i32,
) {
    choose_kana(engine, analysis, segment, KanaStyle::Katakana);
}

unsafe fn choose_kana(
    engine: *const Engine,
    analysis: *mut Analysis,
    segment: i32,
    style: KanaStyle,
) {
    if engine.is_null() || analysis.is_null() || segment < 0 {
        return;
    }
    (&mut *analysis).choose_kana(&(*engine).lexicon, segment as usize, style);
}

#[no_mangle]
pub unsafe extern "C" fn mnext_predict(
    engine: *mut Engine,
    input: *const c_char,
) -> *mut Predictions {
    if engine.is_null() {
        return null_mut();
    }
    let Some(input) = text(input) else {
        return null_mut();
    };
    let engine = &*engine;
    let reading = selected_reading(
        &engine.lexicon,
        &input,
        &engine.connection,
        &engine.learning,
    )
    .map(|state| state.reading)
    .unwrap_or_else(|| romaji::to_kana(&input));
    let items = predict::predict(&engine.lexicon, &reading, &engine.learning, predict::LIMIT);
    if items.is_empty() {
        return null_mut();
    }
    Box::into_raw(Box::new(Predictions { items }))
}

#[no_mangle]
pub unsafe extern "C" fn mnext_predictions_free(predictions: *mut Predictions) {
    if !predictions.is_null() {
        drop(Box::from_raw(predictions));
    }
}

#[no_mangle]
pub unsafe extern "C" fn mnext_prediction_count(predictions: *const Predictions) -> i32 {
    if predictions.is_null() {
        return 0;
    }
    (*predictions).items.len() as i32
}

#[no_mangle]
pub unsafe extern "C" fn mnext_prediction_reading(
    predictions: *const Predictions,
    index: i32,
) -> *mut c_char {
    if predictions.is_null() || index < 0 {
        return null_mut();
    }
    let Some(item) = (&(*predictions).items).get(index as usize) else {
        return null_mut();
    };
    into_c(item.reading.clone())
}

#[no_mangle]
pub unsafe extern "C" fn mnext_prediction_surface(
    engine: *const Engine,
    predictions: *const Predictions,
    index: i32,
    profile: i32,
) -> *mut c_char {
    if engine.is_null() || predictions.is_null() || index < 0 {
        return null_mut();
    }
    let Some(item) = (&(*predictions).items).get(index as usize) else {
        return null_mut();
    };
    into_c(
        (*engine)
            .lexicon
            .surface(item.index, profile_of(profile))
            .to_string(),
    )
}

#[no_mangle]
pub unsafe extern "C" fn mnext_prediction_commit(
    engine: *mut Engine,
    predictions: *const Predictions,
    index: i32,
    profile: i32,
) -> *mut c_char {
    if engine.is_null() || predictions.is_null() || index < 0 {
        return null_mut();
    }
    let Some(item) = (&(*predictions).items).get(index as usize) else {
        return null_mut();
    };
    let engine = &mut *engine;
    engine.learning.record(&item.reading, &item.modern);
    into_c(
        engine
            .lexicon
            .surface(item.index, profile_of(profile))
            .to_string(),
    )
}

#[no_mangle]
pub unsafe extern "C" fn mnext_analysis_free(analysis: *mut Analysis) {
    if !analysis.is_null() {
        drop(Box::from_raw(analysis));
    }
}

#[no_mangle]
pub unsafe extern "C" fn mnext_segment_count(analysis: *const Analysis) -> i32 {
    if analysis.is_null() {
        return 0;
    }
    (*analysis).segment_count() as i32
}

#[no_mangle]
pub unsafe extern "C" fn mnext_candidate_count(analysis: *const Analysis, segment: i32) -> i32 {
    if analysis.is_null() || segment < 0 {
        return 0;
    }
    (*analysis).candidate_count(segment as usize) as i32
}

#[no_mangle]
pub unsafe extern "C" fn mnext_choice(analysis: *const Analysis, segment: i32) -> i32 {
    if analysis.is_null() || segment < 0 {
        return 0;
    }
    let analysis = &*analysis;
    analysis.choices.get(segment as usize).copied().unwrap_or(0) as i32
}

#[no_mangle]
pub unsafe extern "C" fn mnext_current(analysis: *const Analysis) -> i32 {
    if analysis.is_null() {
        return 0;
    }
    (*analysis).current as i32
}

#[no_mangle]
pub unsafe extern "C" fn mnext_choose(
    engine: *mut Engine,
    analysis: *mut Analysis,
    segment: i32,
    candidate: i32,
) {
    if engine.is_null() || analysis.is_null() || segment < 0 || candidate < 0 {
        return;
    }
    let engine = &*engine;
    (*analysis).select(
        &engine.lexicon,
        &engine.connection,
        &engine.learning,
        segment as usize,
        candidate as usize,
    );
}

#[no_mangle]
pub unsafe extern "C" fn mnext_cycle(engine: *mut Engine, analysis: *mut Analysis, segment: i32) {
    if engine.is_null() || analysis.is_null() || segment < 0 {
        return;
    }
    let engine = &*engine;
    (*analysis).cycle(
        &engine.lexicon,
        &engine.connection,
        &engine.learning,
        segment as usize,
    );
}

#[no_mangle]
pub unsafe extern "C" fn mnext_shift(analysis: *mut Analysis, delta: i32) {
    if analysis.is_null() {
        return;
    }
    (*analysis).shift(delta as isize);
}

#[no_mangle]
pub unsafe extern "C" fn mnext_resize(engine: *mut Engine, analysis: *mut Analysis, delta: i32) {
    if engine.is_null() || analysis.is_null() {
        return;
    }
    let engine = &*engine;
    let analysis = &mut *analysis;
    analysis.resize(
        &engine.lexicon,
        &engine.connection,
        &engine.learning,
        delta as isize,
    );
}

#[no_mangle]
pub unsafe extern "C" fn mnext_surface(
    engine: *const Engine,
    analysis: *const Analysis,
    segment: i32,
    profile: i32,
) -> *mut c_char {
    if engine.is_null() || analysis.is_null() || segment < 0 {
        return null_mut();
    }
    let engine = &*engine;
    let analysis = &*analysis;
    into_c(analysis.surface(&engine.lexicon, segment as usize, profile_of(profile)))
}

#[no_mangle]
pub unsafe extern "C" fn mnext_segment_reading(
    analysis: *const Analysis,
    segment: i32,
) -> *mut c_char {
    if analysis.is_null() || segment < 0 {
        return null_mut();
    }
    into_c((*analysis).segment_reading(segment as usize).to_string())
}

#[no_mangle]
pub unsafe extern "C" fn mnext_remaining_reading(analysis: *const Analysis) -> *mut c_char {
    if analysis.is_null() {
        return null_mut();
    }
    into_c((*analysis).remaining_reading().to_string())
}

#[no_mangle]
pub unsafe extern "C" fn mnext_text_through(
    engine: *const Engine,
    analysis: *const Analysis,
    profile: i32,
) -> *mut c_char {
    if engine.is_null() || analysis.is_null() {
        return null_mut();
    }
    let engine = &*engine;
    let analysis = &*analysis;
    into_c(analysis.text_through_current(&engine.lexicon, profile_of(profile)))
}

#[no_mangle]
pub unsafe extern "C" fn mnext_candidate_surface(
    engine: *const Engine,
    analysis: *const Analysis,
    segment: i32,
    candidate: i32,
    profile: i32,
) -> *mut c_char {
    if engine.is_null() || analysis.is_null() || segment < 0 || candidate < 0 {
        return null_mut();
    }
    let engine = &*engine;
    let analysis = &*analysis;
    let Some(surface) = analysis.candidate_surface(
        &engine.lexicon,
        segment as usize,
        candidate as usize,
        profile_of(profile),
    ) else {
        return null_mut();
    };
    into_c(surface)
}

#[no_mangle]
pub unsafe extern "C" fn mnext_text(
    engine: *const Engine,
    analysis: *const Analysis,
    profile: i32,
) -> *mut c_char {
    if engine.is_null() || analysis.is_null() {
        return null_mut();
    }
    let engine = &*engine;
    let analysis = &*analysis;
    into_c(analysis.text(&engine.lexicon, profile_of(profile)))
}

fn learn_through(engine: &mut Engine, analysis: &Analysis, last: usize) {
    let mut pairs: Vec<(String, String, bool)> = Vec::new();
    for position in 0..analysis.segment_count().min(last.saturating_add(1)) {
        let Some(word) = analysis.word(position) else {
            continue;
        };
        let Some(modern) = analysis.candidate_modern(&engine.lexicon, position) else {
            continue;
        };
        let segment = &analysis.segments[position];
        let reading = analysis.reading[segment.begin..segment.end].to_string();
        match word {
            Word::Hiragana | Word::Katakana => {
                if learning::qualifies(&engine.lexicon, &reading, &modern) {
                    pairs.push((reading, modern, true));
                }
            }
            _ => pairs.push((reading, modern, false)),
        }
    }
    for (reading, modern, add_word) in pairs {
        engine.learning.record(&reading, &modern);
        if add_word {
            engine.lexicon.add_learned(&reading, &modern);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn mnext_learn(engine: *mut Engine, analysis: *const Analysis) {
    if engine.is_null() || analysis.is_null() {
        return;
    }
    let analysis = &*analysis;
    if analysis.segment_count() == 0 {
        return;
    }
    learn_through(&mut *engine, analysis, analysis.segment_count() - 1);
}

#[no_mangle]
pub unsafe extern "C" fn mnext_learn_through(
    engine: *mut Engine,
    analysis: *const Analysis,
    segment: i32,
) {
    if engine.is_null() || analysis.is_null() || segment < 0 {
        return;
    }
    learn_through(&mut *engine, &*analysis, segment as usize);
}

#[no_mangle]
pub unsafe extern "C" fn mnext_free_string(value: *mut c_char) {
    if !value.is_null() {
        drop(CString::from_raw(value));
    }
}
