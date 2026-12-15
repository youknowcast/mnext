use std::path::PathBuf;
use std::sync::OnceLock;

use mnext::analysis::{analyze, analyze_input, Analysis, KanaStyle};
use mnext::connection::Connection;
use mnext::convert::NoPreference;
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
    analysis.select(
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
    analysis.choose(0, 2);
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

