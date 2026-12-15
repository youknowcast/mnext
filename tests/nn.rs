use std::ffi::{CStr, CString};
use std::fs;
use std::os::raw::c_char;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use mnext::analysis::{analyze, analyze_input, resolve, Analysis, KanaStyle};
use mnext::capi;
use mnext::connection::Connection;
use mnext::convert::NoPreference;
use mnext::learning::Learning;
use mnext::lexicon::Lexicon;
use mnext::profile::Profile;

struct Data {
    lexicon: Lexicon,
    connection: Connection,
}

fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        Data {
            lexicon: Lexicon::load_without_user_words(
                &directory.join("forms.bin"),
                mnext::markedness::Projection::default(),
            )
            .expect("forms.bin"),
            connection: Connection::load(&directory.join("connection.bin"))
                .expect("connection.bin"),
        }
    })
}

fn analyzed(input: &str) -> Analysis {
    let data = data();
    analyze_input(&data.lexicon, input, &data.connection, &NoPreference).expect(input)
}

fn text(analysis: &Analysis, profile: Profile) -> String {
    analysis.text(&data().lexicon, profile)
}

fn candidate_surfaces(analysis: &Analysis, segment: usize) -> Vec<String> {
    (0..analysis.candidate_count(segment))
        .filter_map(|index| {
            analysis.candidate_surface(&data().lexicon, segment, index, Profile::Gendai)
        })
        .collect()
}

fn unique(values: Vec<String>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for value in values {
        if !result.contains(&value) {
            result.push(value);
        }
    }
    result
}

fn find_candidate(analysis: &Analysis, segment: usize, modern: &str) -> usize {
    candidate_surfaces(analysis, segment)
        .iter()
        .position(|value| value == modern)
        .unwrap_or_else(|| panic!("{modern} が {segment} 番目の候補にない"))
}

fn select(analysis: &mut Analysis, segment: usize, modern: &str) {
    let data = data();
    let candidate = find_candidate(analysis, segment, modern);
    analysis.choose(
        &data.lexicon,
        &data.connection,
        &NoPreference,
        segment,
        candidate,
    );
}

#[test]
fn nn_readings_choose_one_site_at_a_time() {
    let cases = [
        ("konnahannei", "こんな反映"),
        ("sonnahanni", "そんな範圍"),
        ("onnanohannei", "女の反映"),
        ("minnanoikenwohanneisuru", "みんなの意見を反映する"),
    ];
    for (input, expected) in cases {
        assert_eq!(text(&analyzed(input), Profile::Kyu), expected, "{input}");
    }
}

#[test]
fn nn_readings_keep_the_previous_results() {
    let cases = [
        ("hannei", "反映"),
        ("hanni", "範圍"),
        ("konnichi", "今日"),
        ("konnichiha", "こんにちは"),
        ("onna", "女"),
        ("minna", "みんな"),
        ("tanni", "單位"),
        ("manninn", "萬人"),
        ("ninni", "人に"),
        ("henni", "變に"),
        ("itimannenn", "1萬年"),
        ("kinnenn", "近年"),
        ("sinnyuu", "侵入"),
        ("konnyaku", "婚約"),
    ];
    for (input, expected) in cases {
        assert_eq!(text(&analyzed(input), Profile::Kyu), expected, "{input}");
    }
}

#[test]
fn the_other_reading_joins_the_candidates() {
    let cases: &[(&str, usize, &[&str])] = &[
        ("kinnenn", 0, &["近年", "禁煙"]),
        ("sinnyuu", 0, &["侵入", "親友"]),
        ("sennenn", 0, &["専念", "千円"]),
        ("senninn", 0, &["選任", "専任", "仙人", "船員"]),
        ("konnyaku", 0, &["婚約", "こんにゃく"]),
        ("manninn", 0, &["万", "満員"]),
        ("ninni", 0, &["人", "任意"]),
        ("henni", 0, &["変", "変異"]),
        ("itimannenn", 0, &["1", "一万円"]),
        ("itimannenn", 2, &["年", "円"]),
    ];
    for (input, segment, expected) in cases {
        let analysis = analyzed(input);
        let surfaces = unique(candidate_surfaces(&analysis, *segment));
        assert!(
            surfaces.starts_with(
                &expected
                    .iter()
                    .map(|value| value.to_string())
                    .collect::<Vec<_>>()
            ),
            "{input} {segment}: {surfaces:?}"
        );
    }
}

#[test]
fn readings_without_another_word_keep_their_candidates() {
    let data = data();
    for input in ["onna", "minna", "konnichiha"] {
        let analysis = analyzed(input);
        let plain = analyze(
            &data.lexicon,
            &analysis.reading,
            &data.connection,
            &NoPreference,
        )
        .expect(input);
        for segment in 0..analysis.segment_count() {
            assert_eq!(
                candidate_surfaces(&analysis, segment),
                candidate_surfaces(&plain, segment),
                "{input} {segment}"
            );
        }
    }
}

#[test]
fn choosing_the_other_reading_reanalyzes_the_rest_and_cycles_back() {
    let data = data();
    let mut analysis = analyzed("manninn");
    assert_eq!(analysis.segment_count(), 2);
    select(&mut analysis, 0, "満員");
    assert_eq!(analysis.segment_count(), 1);
    assert_eq!(text(&analysis, Profile::Gendai), "満員");

    analysis.cycle(&data.lexicon, &data.connection, &NoPreference, 0);
    assert_eq!(analysis.segment_count(), 2);
    assert_eq!(analysis.segment_reading(0), "まん");
    assert_eq!(text(&analysis, Profile::Gendai), "マン人");

    let count = analysis.candidate_count(0);
    for _ in 0..count {
        if text(&analysis, Profile::Gendai) == "万人" {
            break;
        }
        analysis.cycle(&data.lexicon, &data.connection, &NoPreference, 0);
    }
    assert_eq!(text(&analysis, Profile::Gendai), "万人");
    assert_eq!(analysis.segment_count(), 2);
}

#[test]
fn a_later_segment_can_take_the_other_reading() {
    let mut analysis = analyzed("itimannenn");
    select(&mut analysis, 2, "円");
    assert_eq!(text(&analysis, Profile::Gendai), "1万円");
}

#[test]
fn earlier_segments_keep_their_choices() {
    let mut analysis = analyzed("kyouhamanninndesu");
    analysis.choose(&data().lexicon, &data().connection, &NoPreference, 0, 2);
    let first = analysis.surface(&data().lexicon, 0, Profile::Gendai);
    select(&mut analysis, 2, "満員");
    assert_eq!(analysis.surface(&data().lexicon, 0, Profile::Gendai), first);
    assert_eq!(analysis.segment_count(), 4);
}

#[test]
fn katakana_uses_the_new_reading() {
    let data = data();
    let mut analysis = analyzed("manninn");
    select(&mut analysis, 0, "満員");
    assert!(analysis.choose_kana(&data.lexicon, 0, KanaStyle::Katakana));
    assert_eq!(
        analysis.surface(&data.lexicon, 0, Profile::Gendai),
        "マンイン"
    );
}

#[test]
fn resizing_adds_words_of_the_new_length_only() {
    let data = data();
    let mut analysis = analyzed("manninn");
    analysis.resize(&data.lexicon, &data.connection, &NoPreference, 2);
    assert_eq!(analysis.segment_count(), 1);
    assert_eq!(analysis.segment_reading(0), "まんにん");
    let surfaces = unique(candidate_surfaces(&analysis, 0));
    assert_eq!(&surfaces[..2], ["万人", "満員"]);
}

fn temp_dir(name: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("mnext-nn-{}-{name}-{stamp}", process::id()));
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

fn engine(path: &Path) -> *mut capi::Engine {
    let learning = CString::new(path.to_str().expect("path")).expect("cstring");
    let engine = capi::mnext_engine_new(
        data_file("forms.bin").as_ptr(),
        data_file("connection.bin").as_ptr(),
        learning.as_ptr(),
    );
    assert!(!engine.is_null());
    engine
}

fn capi_analysis(engine: *mut capi::Engine, input: &str) -> *mut Analysis {
    let input = CString::new(input).expect("cstring");
    let analysis = unsafe { capi::mnext_analyze(engine, input.as_ptr()) };
    assert!(!analysis.is_null());
    analysis
}

fn capi_first(engine: *mut capi::Engine, analysis: *const Analysis) -> String {
    take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, 0, 1) })
}

fn capi_learn_first(engine: *mut capi::Engine, input: &str, modern: &str) {
    let analysis = capi_analysis(engine, input);
    let count = unsafe { capi::mnext_candidate_count(analysis, 0) };
    let mut found = false;
    for candidate in 0..count {
        let surface =
            take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, candidate, 1) });
        if surface == modern {
            unsafe { capi::mnext_choose(engine, analysis, 0, candidate) };
            found = true;
            break;
        }
    }
    assert!(found, "{input}: {modern} がない");
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
}

#[test]
fn learning_picks_the_confirmed_reading_first() {
    let directory = temp_dir("learning");
    let learning = directory.join("learning.tsv");
    let engine = engine(&learning);
    let cases = [
        ("manninn", "満員", "まんいん"),
        ("ninni", "任意", "にんい"),
        ("henni", "変異", "へんい"),
        ("kinnenn", "禁煙", "きんえん"),
        ("itimannenn", "一万円", "いちまんえん"),
    ];
    for (input, modern, reading) in cases {
        capi_learn_first(engine, input, modern);
        let saved = fs::read_to_string(&learning).expect("learning.tsv");
        assert!(
            saved.contains(&format!("{reading}\t{modern}\t")),
            "{reading}\t{modern}: {saved}"
        );
        let analysis = capi_analysis(engine, input);
        assert_eq!(capi_first(engine, analysis), modern, "{input}");
        unsafe { capi::mnext_analysis_free(analysis) };
    }

    let analysis = capi_analysis(engine, "henni");
    let count = unsafe { capi::mnext_candidate_count(analysis, 0) };
    for candidate in 0..count {
        let surface =
            take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, candidate, 1) });
        if surface == "変" {
            unsafe { capi::mnext_choose(engine, analysis, 0, candidate) };
            break;
        }
    }
    unsafe { capi::mnext_learn(engine, analysis) };
    let text = take(unsafe { capi::mnext_text(engine, analysis, 1) });
    assert_eq!(text, "変に");
    unsafe { capi::mnext_analysis_free(analysis) };

    let analysis = capi_analysis(engine, "henni");
    assert_eq!(capi_first(engine, analysis), "変");
    unsafe { capi::mnext_analysis_free(analysis) };

    for (input, modern, other) in [
        ("manninn", "満員", "万人"),
        ("ninni", "任意", "人"),
        ("henni", "変異", "変"),
        ("kinnenn", "禁煙", "近年"),
    ] {
        for _ in 0..2 {
            capi_learn_first(engine, input, modern);
        }
        let analysis = capi_analysis(engine, input);
        let count = unsafe { capi::mnext_candidate_count(analysis, 0) };
        let surfaces: Vec<String> = (0..count)
            .map(|candidate| {
                take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, candidate, 1) })
            })
            .collect();
        assert!(
            surfaces.contains(&other.to_string()),
            "{input}: {surfaces:?}"
        );
        unsafe { capi::mnext_analysis_free(analysis) };
    }
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn display_reading_uses_the_dictionary() {
    let data = data();
    let cases = [
        ("hannei", "はんえい"),
        ("onna", "おんな"),
        ("konnichiha", "こんにちは"),
        ("hann", "はん"),
    ];
    for (input, expected) in cases {
        let state = resolve(&data.lexicon, input, &data.connection, &NoPreference);
        assert_eq!(state.text, expected, "{input}");
    }
    assert_eq!(text(&analyzed("han'ei"), Profile::Kyu), "反映");
}

fn resize(analysis: &mut Analysis, delta: isize) {
    let data = data();
    analysis.resize(&data.lexicon, &data.connection, &NoPreference, delta);
}

#[test]
fn learned_other_reading_keeps_the_first_candidate() {
    let directory = temp_dir("other-first");
    let learning = directory.join("learning.tsv");
    fs::write(
        &learning,
        "# reading\tmodern\tcount\nに\tに\t3\nの\tの\t3\nな\tな\t3\nじんい\t人為\t1\nろくまんえん\t六万円\t1\n",
    )
    .unwrap();
    let engine = engine(&learning);
    for (input, expected) in [("zinnikai", "人為会"), ("rokumannenn", "六万円")] {
        let analysis = capi_analysis(engine, input);
        let rendered = take(unsafe { capi::mnext_text(engine, analysis, 1) });
        assert_eq!(rendered, expected, "{input}");
        let mut readings = String::new();
        for segment in 0..unsafe { capi::mnext_segment_count(analysis) } {
            readings.push_str(&take(unsafe {
                capi::mnext_segment_reading(analysis, segment)
            }));
        }
        let whole = take(unsafe {
            let input = CString::new(input).unwrap();
            capi::mnext_reading(engine, input.as_ptr())
        });
        assert_eq!(readings, whole, "{input}");
        unsafe { capi::mnext_analysis_free(analysis) };
    }
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn resized_first_segment_keeps_its_own_candidate_first() {
    let directory = temp_dir("resized-first");
    let learning = directory.join("learning.tsv");
    let engine = engine(&learning);
    let analysis = capi_analysis(engine, "ninni");
    unsafe { capi::mnext_resize(engine, analysis, 1) };
    assert_eq!(
        take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, 0, 1) }),
        "ニンニ"
    );
    assert_eq!(
        take(unsafe { capi::mnext_surface(engine, analysis, 0, 1) }),
        "ニンニ"
    );
    assert_eq!(
        take(unsafe { capi::mnext_segment_reading(analysis, 0) }),
        "にんに"
    );
    let count = unsafe { capi::mnext_candidate_count(analysis, 0) };
    for candidate in 0..count {
        let surface =
            take(unsafe { capi::mnext_candidate_surface(engine, analysis, 0, candidate, 1) });
        if surface == "任意" {
            unsafe { capi::mnext_choose(engine, analysis, 0, candidate) };
            break;
        }
    }
    assert_eq!(
        take(unsafe { capi::mnext_segment_reading(analysis, 0) }),
        "にんい"
    );
    unsafe { capi::mnext_learn(engine, analysis) };
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("にんい\t任意\t1"), "{saved}");
    assert!(!saved.contains("にんに\t任意"), "{saved}");
    unsafe { capi::mnext_analysis_free(analysis) };
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn choosing_an_earlier_segment_keeps_a_later_choice() {
    let mut analysis = analyzed("itimannenn");
    select(&mut analysis, 2, "円");
    select(&mut analysis, 0, "一");
    assert_eq!(text(&analysis, Profile::Gendai), "一万円");
}

#[test]
fn other_reading_limit_uses_the_remaining_cost() {
    let analysis = analyzed("onnanozyunnihonzinnwosuru");
    assert_eq!(
        candidate_surfaces(&analysis, 2),
        vec!["純日本人", "じゅんにほんじん", "ジュンニホンジン"]
    );
}

#[test]
fn resizing_after_choosing_does_not_change_the_lists() {
    let data = data();
    let mut plain = analyzed("turemodoseruga");
    let mut chosen = analyzed("turemodoseruga");
    let segment = 1;
    let index = 9.min(chosen.candidate_count(segment) - 1);
    chosen.choose(
        &data.lexicon,
        &data.connection,
        &NoPreference,
        segment,
        index,
    );
    resize(&mut plain, -1);
    resize(&mut chosen, -1);
    assert_eq!(plain.segment_count(), chosen.segment_count());
    for segment in 0..plain.segment_count() {
        assert_eq!(
            candidate_surfaces(&plain, segment),
            candidate_surfaces(&chosen, segment),
            "{segment}"
        );
        assert_eq!(
            plain.segment_reading(segment),
            chosen.segment_reading(segment),
            "{segment}"
        );
    }
}

#[test]
fn cycling_back_restores_all_segments() {
    let data = data();
    for (input, segment) in [("nanahyakumannenn", 0), ("watasinomonninituite", 2)] {
        let mut analysis = analyzed(input);
        let texts: Vec<String> = (0..analysis.segment_count())
            .map(|index| analysis.surface(&data.lexicon, index, Profile::Gendai))
            .collect();
        let readings: Vec<String> = (0..analysis.segment_count())
            .map(|index| analysis.segment_reading(index).to_string())
            .collect();
        let count = analysis.candidate_count(segment);
        for _ in 0..count {
            analysis.cycle(&data.lexicon, &data.connection, &NoPreference, segment);
        }
        assert_eq!(analysis.segment_count(), texts.len(), "{input}");
        assert_eq!(
            (0..analysis.segment_count())
                .map(|index| analysis.surface(&data.lexicon, index, Profile::Gendai))
                .collect::<Vec<_>>(),
            texts,
            "{input}"
        );
        assert_eq!(
            (0..analysis.segment_count())
                .map(|index| analysis.segment_reading(index).to_string())
                .collect::<Vec<_>>(),
            readings,
            "{input}"
        );
    }
}

#[test]
fn learning_the_next_reading_selects_it_next_time() {
    let directory = temp_dir("next-reading");
    let learning = directory.join("learning.tsv");
    let engine = engine(&learning);
    let analysis = capi_analysis(engine, "itimannenn");
    let count = unsafe { capi::mnext_candidate_count(analysis, 2) };
    let mut found = false;
    for candidate in 0..count {
        let surface =
            take(unsafe { capi::mnext_candidate_surface(engine, analysis, 2, candidate, 1) });
        if surface == "円" {
            unsafe { capi::mnext_choose(engine, analysis, 2, candidate) };
            found = true;
            break;
        }
    }
    assert!(found);
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };

    let analysis = capi_analysis(engine, "itimannenn");
    assert_eq!(
        take(unsafe { capi::mnext_text(engine, analysis, 1) }),
        "1万円"
    );
    let whole = take(unsafe {
        let input = CString::new("itimannenn").unwrap();
        capi::mnext_reading(engine, input.as_ptr())
    });
    assert_eq!(whole, "いちまんえん");
    let mut readings = String::new();
    for segment in 0..unsafe { capi::mnext_segment_count(analysis) } {
        readings.push_str(&take(unsafe {
            capi::mnext_segment_reading(analysis, segment)
        }));
    }
    assert_eq!(readings, whole);
    unsafe { capi::mnext_analysis_free(analysis) };
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn words_learned_elsewhere_do_not_change_the_reading() {
    let data = data();
    let mut learning = Learning::in_memory();
    for (reading, modern) in [
        ("おはなし", "お話"),
        ("おしごと", "お仕事"),
        ("おへや", "お部屋"),
        ("いない", "以内"),
        ("あい", "愛"),
        ("ほん", "本"),
        ("にん", "人"),
    ] {
        for _ in 0..3 {
            learning.record(reading, modern);
        }
    }
    for (input, expected) in [
        ("zibunnohanasi", "じぶんのはなし"),
        ("zibunnosigoto", "じぶんのしごと"),
        ("nihonnoheya", "にほんのへや"),
        ("sinnbunninai", "しんぶんにない"),
        ("zibunnai", "じぶんない"),
    ] {
        let state = resolve(&data.lexicon, input, &data.connection, &learning);
        assert_eq!(state.text, expected, "{input}");
    }
}

fn capi_choose(engine: *mut capi::Engine, analysis: *mut Analysis, segment: i32, modern: &str) {
    let count = unsafe { capi::mnext_candidate_count(analysis, segment) };
    let candidate = (0..count)
        .find(|&candidate| {
            take(unsafe { capi::mnext_candidate_surface(engine, analysis, segment, candidate, 1) })
                == modern
        })
        .unwrap_or_else(|| panic!("{modern} が {segment} 番目の候補にない"));
    unsafe { capi::mnext_choose(engine, analysis, segment, candidate) };
}

fn capi_text(engine: *mut capi::Engine, input: &str) -> String {
    let analysis = capi_analysis(engine, input);
    let text = take(unsafe { capi::mnext_text(engine, analysis, 1) });
    unsafe { capi::mnext_analysis_free(analysis) };
    text
}

#[test]
fn a_confirmed_cut_is_remembered_with_its_neighbours() {
    let directory = temp_dir("cut");
    let learning = directory.join("learning.tsv");
    let engine = engine(&learning);
    assert_eq!(capi_text(engine, "zibunnokane"), "自分お金");
    let analysis = capi_analysis(engine, "zibunnokane");
    capi_choose(engine, analysis, 1, "の");
    unsafe { capi::mnext_learn(engine, analysis) };
    unsafe { capi::mnext_analysis_free(analysis) };
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("じぶん|の\t\t1"), "{saved}");
    assert_eq!(capi_text(engine, "zibunnokane"), "自分の金");
    assert_eq!(capi_text(engine, "nihonnomise"), "日本お店");
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_partial_commit_remembers_only_the_committed_cuts() {
    let directory = temp_dir("partial-cut");
    let learning = directory.join("learning.tsv");
    let engine = engine(&learning);
    let analysis = capi_analysis(engine, "zibunnokane");
    capi_choose(engine, analysis, 1, "の");
    unsafe { capi::mnext_learn_through(engine, analysis, 0) };
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("じぶん\t自分\t1"), "{saved}");
    assert!(!saved.contains('|'), "{saved}");
    unsafe { capi::mnext_learn_through(engine, analysis, 1) };
    let saved = fs::read_to_string(&learning).expect("learning.tsv");
    assert!(saved.contains("じぶん|の\t\t1"), "{saved}");
    unsafe { capi::mnext_analysis_free(analysis) };
    unsafe { capi::mnext_engine_free(engine) };
    fs::remove_dir_all(&directory).unwrap();
}
