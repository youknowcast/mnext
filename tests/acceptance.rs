use std::path::PathBuf;
use std::sync::OnceLock;

use mnext::analysis::{analyze, analyze_single, Analysis, KanaStyle};
use mnext::connection::Connection;
use mnext::convert::{best_path, word_surface, NoPreference};
use mnext::learning::Learning;
use mnext::lexicon::Lexicon;
use mnext::profile::Profile;
use mnext::romaji;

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

fn convert(input: &str, profile: Profile) -> String {
    let data = data();
    let reading = romaji::to_kana(input);
    let path = best_path(&data.lexicon, &reading, &data.connection, &NoPreference).expect("path");
    path.iter()
        .map(|segment| {
            word_surface(
                &data.lexicon,
                segment.word,
                &reading[segment.begin..segment.end],
                profile,
            )
        })
        .collect()
}

fn candidates(input: &str, profile: Profile) -> Vec<String> {
    let data = data();
    let reading = romaji::to_kana(input);
    data.lexicon
        .candidates(&reading, 0, reading.len())
        .iter()
        .map(|index| {
            format!(
                "{}→{}",
                data.lexicon.entry(*index).modern,
                data.lexicon.surface(*index, profile)
            )
        })
        .collect()
}

#[test]
fn souiu_in_both_profiles() {
    assert_eq!(convert("souiu", Profile::Kyu), "さういふ");
    assert_eq!(convert("souiu", Profile::Maruya), "さういふ");
}

#[test]
fn souiubenkai_differs_by_profile() {
    assert_eq!(convert("souiubenkai", Profile::Kyu), "さういふ辯解");
    assert_eq!(convert("souiubenkai", Profile::Maruya), "さういふ弁解");
}

#[test]
fn long_span_converts_in_one_pass() {
    assert_eq!(
        convert("souiubenkaihairanai", Profile::Kyu),
        "さういふ辯解は要らない"
    );
    assert_eq!(
        convert("souiubenkaihairanai", Profile::Maruya),
        "さういふ弁解は要らない"
    );
}

#[test]
fn kanji_follow_the_profile() {
    assert_eq!(convert("bungakubu", Profile::Kyu), "文學部");
    assert_eq!(convert("bungakubu", Profile::Maruya), "文学部");
    assert_eq!(convert("geijutsu", Profile::Kyu), "藝術");
    assert_eq!(convert("geijutsu", Profile::Maruya), "藝術");
}

#[test]
fn henshuu_prefers_the_old_word_form_in_kyu() {
    assert_eq!(convert("hensyuu", Profile::Kyu), "編輯");
    assert_eq!(convert("hensyuu", Profile::Maruya), "編集");
    assert_eq!(convert("hensyuu", Profile::Gendai), "編集");
}

#[test]
fn nn_before_a_vowel_is_always_hatsuon() {
    for (input, expected) in [
        ("hanni", "範圍"),
        ("hannei", "反映"),
        ("konnnahannei", "こんな反映"),
        ("minnnanoikennwohanneisuru", "みんなの意見を反映する"),
        ("manninn", "滿員"),
        ("kinnenn", "禁煙"),
        ("itimannenn", "一萬圓"),
        ("onnna", "女"),
    ] {
        assert_eq!(convert(input, Profile::Kyu), expected, "{input}");
    }
}

#[test]
fn wago_forms_inside_compounds() {
    assert_eq!(convert("onegaisimasu", Profile::Kyu), "お願ひします");
    assert_eq!(convert("onegai", Profile::Kyu), "お願ひ");
    assert_eq!(convert("otsukai", Profile::Kyu), "お使ひ");
    assert_eq!(convert("okaimono", Profile::Kyu), "お買ひ物");
    assert_eq!(convert("negaigoto", Profile::Kyu), "願ひ事");
    assert_eq!(convert("itadaiteiru", Profile::Kyu), "いただいてゐる");
}

#[test]
fn verb_forms_come_from_rules_and_words() {
    assert_eq!(convert("iou", Profile::Kyu), "言はう");
    assert!(candidates("iu", Profile::Kyu).contains(&"言う→言ふ".to_string()));

    let data = data();
    let mut analysis = analyze(&data.lexicon, "いった", &data.connection, &NoPreference).unwrap();
    let position = analysis.candidates[0]
        .iter()
        .position(|word| {
            word.index()
                .is_some_and(|index| data.lexicon.entry(index).modern == "言っ")
        })
        .expect("言っ");
    analysis.choose(0, position);
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), "言つた");
}

#[test]
fn homophones_keep_their_own_spelling() {
    assert_eq!(convert("iru", Profile::Kyu), "ゐる");
    let found = candidates("iru", Profile::Kyu);
    assert!(found.contains(&"要る→要る".to_string()));
    assert!(found.contains(&"入る→入る".to_string()));
}

#[test]
fn ambiguous_kana_lemmas_leave_other_words_alone() {
    let kuidaore = candidates("kuidaore", Profile::Kyu);
    assert!(kuidaore.contains(&"食いだおれ→食ひだふれ".to_string()));
    assert!(!kuidaore
        .iter()
        .any(|candidate| candidate.contains("食ひだをれ")));

    let tudureori = candidates("tudureori", Profile::Kyu);
    assert!(tudureori.contains(&"つづれおり→つづれおり".to_string()));
    assert!(!tudureori.contains(&"つづれおり→つづれをり".to_string()));

    let orosisoba = candidates("orosisoba", Profile::Kyu);
    assert!(!orosisoba
        .iter()
        .any(|candidate| candidate.contains("をらしそば")));

    let sueru = candidates("sueru", Profile::Kyu);
    assert!(sueru.contains(&"すえる→すえる".to_string()));
    assert!(sueru.contains(&"据える→据ゑる".to_string()));
    assert!(!sueru.iter().any(|candidate| candidate.ends_with("→すゑる")));
}

#[test]
fn past_form_needs_no_context() {
    assert_eq!(
        convert("heyanihakaregaita", Profile::Kyu),
        "部屋には彼がゐた"
    );
}

#[test]
fn kyu_keeps_kyo_and_syo_in_new_forms() {
    assert_eq!(convert("konkyo", Profile::Kyu), "根拠");
    assert_eq!(convert("syori", Profile::Kyu), "処理");
    assert_eq!(convert("kyoten", Profile::Kyu), "拠點");
    assert_eq!(convert("konkyo", Profile::Maruya), "根拠");
}

#[test]
fn word_exception_beats_char_table() {
    assert_eq!(convert("hanabira", Profile::Kyu), "花瓣");
    assert_eq!(convert("hanabira", Profile::Maruya), "花弁");
    assert_eq!(convert("bengo", Profile::Kyu), "辯護");
    assert_eq!(convert("bengo", Profile::Maruya), "弁護");
}

#[test]
fn cost_override_keeps_a_word_from_splitting() {
    assert_eq!(convert("siteki", Profile::Kyu), "指摘");
    assert_eq!(convert("siteki", Profile::Maruya), "指摘");
    assert_eq!(convert("sitekiga", Profile::Kyu), "指摘が");
}

#[test]
fn sentence_needs_the_connection_matrix() {
    assert_eq!(
        convert("kyouhatoukyoudekaigigaaru", Profile::Kyu),
        "けふは東京で會議がある"
    );
}

#[test]
fn romaji_accepts_common_variants() {
    assert_eq!(romaji::to_kana("tasikani"), "たしかに");
    assert_eq!(romaji::to_kana("sya"), "しゃ");
    assert_eq!(romaji::to_kana("tu"), "つ");
    assert_eq!(romaji::to_kana("xtu"), "っ");
    assert_eq!(romaji::to_kana("n'"), "ん");
    assert_eq!(romaji::to_kana("vu"), "ゔ");
    assert_eq!(romaji::to_kana("kitte"), "きって");
    assert_eq!(romaji::to_kana("arufabetto"), "あるふぁべっと");
    assert_eq!(romaji::to_kana("fa"), "ふぁ");
    assert_eq!(romaji::to_kana("va"), "ゔぁ");
    assert_eq!(romaji::to_kana("thi"), "てぃ");
    assert_eq!(romaji::to_kana("tya"), "ちゃ");
    assert_eq!(romaji::to_kana("tyi"), "ちぃ");
    assert_eq!(romaji::to_kana("tye"), "ちぇ");
    assert_eq!(romaji::to_kana("tyekku"), "ちぇっく");
    assert_eq!(romaji::to_kana("hannei"), "はんえい");
    assert_eq!(romaji::to_kana("honnya"), "ほんや");
    assert_eq!(romaji::to_kana("onnna"), "おんな");
    assert_eq!(romaji::to_kana("konnnichi"), "こんにち");
    assert_eq!(romaji::to_kana("konnnyaku"), "こんにゃく");
    assert_eq!(romaji::to_kana("shinbun"), "しんぶん");
    assert_eq!(romaji::to_kana("cya"), "ちゃ");
    assert_eq!(romaji::to_kana("dye"), "ぢぇ");
}

#[test]
fn vocabulary_changes_kana_words() {
    assert_eq!(convert("souiukoto", Profile::Kyu), "さういふこと");
    assert_eq!(convert("souiukoto", Profile::Maruya), "さういふこと");
}

#[test]
fn modern_profile_passes_through() {
    assert_eq!(
        convert("souiubenkaihairanai", Profile::Gendai),
        "そういう弁解は要らない"
    );
}

#[test]
fn learning_flips_the_ambiguous_word() {
    let data = data();
    let reading = "きのうはあめだった";
    let path = best_path(&data.lexicon, reading, &data.connection, &NoPreference).unwrap();
    let before: String = path
        .iter()
        .map(|segment| {
            word_surface(
                &data.lexicon,
                segment.word,
                &reading[segment.begin..segment.end],
                Profile::Kyu,
            )
        })
        .collect();
    assert!(before.starts_with("機能"), "{before}");

    let mut learning = Learning::in_memory();
    learning.record("きのう", "昨日");
    let path = best_path(&data.lexicon, reading, &data.connection, &learning).unwrap();
    let after: String = path
        .iter()
        .map(|segment| {
            word_surface(
                &data.lexicon,
                segment.word,
                &reading[segment.begin..segment.end],
                Profile::Kyu,
            )
        })
        .collect();
    assert!(after.starts_with("昨日"), "{after}");
}

#[test]
fn analysis_lists_candidates_per_segment() {
    let data = data();
    let analysis = analyze(&data.lexicon, "いる", &data.connection, &NoPreference).unwrap();
    assert_eq!(analysis.segment_count(), 1);
    assert!(analysis.candidate_count(0) >= 3);
    let surfaces: Vec<String> = (0..analysis.candidate_count(0))
        .map(|index| {
            analysis
                .candidate_surface(&data.lexicon, 0, index, Profile::Kyu)
                .expect("surface")
        })
        .collect();
    assert!(surfaces.iter().any(|surface| surface == "ゐる"));
    assert!(surfaces.iter().any(|surface| surface == "要る"));
}

#[test]
fn unknown_kana_becomes_katakana() {
    assert_eq!(convert("vuvu", Profile::Kyu), "ヴヴ");
}

#[test]
fn unknown_ascii_passes_through() {
    assert_eq!(convert("zzz", Profile::Gendai), "っっz");
    assert_eq!(convert("zzz", Profile::Kyu), "つつz");
}

#[test]
fn known_path_wins_over_unknown() {
    assert_eq!(convert("zuzuzu", Profile::Kyu), "ずずず");
}

#[test]
fn unknown_word_joins_known_words() {
    let text = convert("vuvukyou", Profile::Kyu);
    assert!(text.starts_with("ヴヴ"), "{text}");
    assert!(text.chars().count() > 2, "{text}");
}

#[test]
fn unknown_segment_has_its_own_candidates() {
    let data = data();
    let analysis = analyze(&data.lexicon, "ゔゔきょう", &data.connection, &NoPreference).unwrap();
    assert_eq!(analysis.segment_count(), 2);
    assert_eq!(analysis.candidates[0].len(), 2);
    assert_eq!(
        analysis
            .candidate_surface(&data.lexicon, 0, 0, Profile::Kyu)
            .unwrap(),
        "ヴヴ"
    );
    assert_eq!(
        analysis
            .candidate_surface(&data.lexicon, 0, 1, Profile::Kyu)
            .unwrap(),
        "ゔゔ"
    );
    assert!(analysis.candidate_count(1) > 1);
    assert!(analysis
        .text(&data.lexicon, Profile::Kyu)
        .starts_with("ヴヴ"));
}

#[test]
fn literal_kana_candidates_follow_dictionary_candidates() {
    let data = data();
    let analysis = analyze(&data.lexicon, "ご", &data.connection, &NoPreference).unwrap();
    let moderns: Vec<String> = analysis.candidates[0]
        .iter()
        .map(|&word| mnext::convert::word_modern(&data.lexicon, word, "ご"))
        .collect();
    assert_eq!(
        moderns.iter().filter(|modern| *modern == "ゴ").count(),
        1,
        "{moderns:?}"
    );
    assert_eq!(
        moderns.iter().filter(|modern| *modern == "ご").count(),
        1,
        "{moderns:?}"
    );

    let nyanko = analyze(&data.lexicon, "にゃんこ", &data.connection, &NoPreference).unwrap();
    let hiragana = (0..nyanko.candidate_count(0))
        .filter(|&index| {
            nyanko
                .candidate_surface(&data.lexicon, 0, index, Profile::Gendai)
                .unwrap()
                == "にゃんこ"
        })
        .count();
    assert_eq!(hiragana, 1);

    let digits = analyze(&data.lexicon, "123", &data.connection, &NoPreference).unwrap();
    let surfaces: Vec<String> = (0..digits.candidate_count(0))
        .filter_map(|index| digits.candidate_surface(&data.lexicon, 0, index, Profile::Kyu))
        .collect();
    assert_eq!(surfaces, ["123", "１２３", "一二三", "百二十三"]);
}

#[test]
fn duplicate_moderns_keep_their_old_kana_forms() {
    let data = data();
    let analysis = analyze_single(&data.lexicon, "うえ", &data.connection, &NoPreference).unwrap();
    let surfaces: Vec<String> = (0..analysis.candidate_count(0))
        .filter_map(|index| analysis.candidate_surface(&data.lexicon, 0, index, Profile::Kyu))
        .collect();
    assert!(surfaces.contains(&"うへ".to_string()), "{surfaces:?}");
    assert!(surfaces.contains(&"うゑ".to_string()), "{surfaces:?}");
}

fn resize(analysis: &mut Analysis, delta: isize) {
    let data = data();
    analysis.resize(&data.lexicon, &data.connection, &NoPreference, delta);
}

#[test]
fn boundary_resize_updates_split_and_surface() {
    let data = data();
    let mut analysis = analyze(
        &data.lexicon,
        "きょうとうきょう",
        &data.connection,
        &NoPreference,
    )
    .unwrap();
    assert_eq!(analysis.segment_count(), 2);
    assert_eq!(
        (analysis.segments[0].begin, analysis.segments[0].end),
        (0, 9)
    );
    assert_eq!(
        (analysis.segments[1].begin, analysis.segments[1].end),
        (9, 24)
    );
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), "けふ東京");

    analysis.choose(0, 1);
    analysis.choose(1, 1);

    resize(&mut analysis, 1);
    assert_eq!(
        (analysis.segments[0].begin, analysis.segments[0].end),
        (0, 12)
    );
    assert_eq!(
        (analysis.segments[1].begin, analysis.segments[1].end),
        (12, 24)
    );
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), "京都右京");
    assert_eq!(analysis.choices, vec![0, 0]);

    resize(&mut analysis, -1);
    assert_eq!(
        (analysis.segments[0].begin, analysis.segments[0].end),
        (0, 9)
    );
    assert_eq!(
        (analysis.segments[1].begin, analysis.segments[1].end),
        (9, 24)
    );
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), "けふ東京");
}

#[test]
fn digits_offer_half_full_and_kanji_candidates() {
    let data = data();
    let analysis = analyze(&data.lexicon, "123", &data.connection, &NoPreference).unwrap();
    assert_eq!(analysis.segment_count(), 1);
    let surfaces: Vec<String> = (0..analysis.candidate_count(0))
        .filter_map(|index| analysis.candidate_surface(&data.lexicon, 0, index, Profile::Kyu))
        .collect();
    assert_eq!(&surfaces[..4], ["123", "１２３", "一二三", "百二十三"]);
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), "123");
}

#[test]
fn symbol_keys_offer_full_width_first() {
    let data = data();
    let analysis = analyze(&data.lexicon, ",", &data.connection, &NoPreference).unwrap();
    let surfaces: Vec<String> = (0..analysis.candidate_count(0))
        .filter_map(|index| analysis.candidate_surface(&data.lexicon, 0, index, Profile::Kyu))
        .collect();
    assert_eq!(surfaces, ["，", ","]);
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), "，");
}

#[test]
fn adjacent_symbol_keys_stay_separate() {
    let data = data();
    let analysis = analyze(&data.lexicon, "!?", &data.connection, &NoPreference).unwrap();
    assert_eq!(analysis.segment_count(), 2);
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), "！？");
}

#[test]
fn symbol_names_join_the_candidates() {
    let data = data();
    let analysis = analyze(&data.lexicon, "かっこ", &data.connection, &NoPreference).unwrap();
    assert_eq!(analysis.segment_count(), 1);
    let surfaces: Vec<String> = (0..analysis.candidate_count(0))
        .filter_map(|index| analysis.candidate_surface(&data.lexicon, 0, index, Profile::Kyu))
        .collect();
    assert!(surfaces.contains(&"（".to_string()), "{surfaces:?}");
    assert!(surfaces.contains(&"）".to_string()), "{surfaces:?}");
}

#[test]
fn learning_promotes_a_literal_choice() {
    let data = data();
    let mut learning = Learning::in_memory();
    learning.record(",", ",");
    let analysis = analyze(&data.lexicon, ",", &data.connection, &learning).unwrap();
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), ",");
}

#[test]
fn resizing_right_takes_a_whole_next_segment() {
    let data = data();
    let mut analysis = analyze(&data.lexicon, "にゃんご", &data.connection, &NoPreference).unwrap();
    assert_eq!(analysis.segment_count(), 2);
    resize(&mut analysis, 1);
    assert_eq!(analysis.segment_count(), 1);
    assert_eq!(
        (analysis.segments[0].begin, analysis.segments[0].end),
        (0, 12)
    );
    let modern: Vec<String> = (0..analysis.candidate_count(0))
        .filter_map(|index| analysis.candidate_surface(&data.lexicon, 0, index, Profile::Gendai))
        .collect();
    assert_eq!(modern, ["ニャンゴ", "にゃんご"]);
    let kyu: Vec<String> = (0..analysis.candidate_count(0))
        .filter_map(|index| analysis.candidate_surface(&data.lexicon, 0, index, Profile::Kyu))
        .collect();
    assert_eq!(kyu, ["ニャンゴ", "にやんご"]);
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), "ニャンゴ");
}

#[test]
fn whole_input_katakana_closes_the_first_candidate_list() {
    let data = data();
    let mut analysis = analyze(&data.lexicon, "にゃんご", &data.connection, &NoPreference).unwrap();
    let split = analysis.text(&data.lexicon, Profile::Kyu);
    assert_eq!(analysis.segment_count(), 2);
    let last = analysis.candidate_count(0) - 1;
    assert_eq!(
        analysis
            .candidate_surface(&data.lexicon, 0, last, Profile::Kyu)
            .unwrap(),
        "ニャンゴ"
    );

    analysis.choose(0, last);
    assert_eq!(analysis.segment_count(), 1);
    assert_eq!(analysis.segment_reading(0), "にゃんご");
    assert_eq!(analysis.remaining_reading(), "");
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), "ニャンゴ");

    analysis.cycle(0);
    assert_eq!(analysis.segment_count(), 2);
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), split);
}

#[test]
fn whole_input_katakana_is_only_for_short_split_kana() {
    let data = data();
    for reading in ["けいき", "1にゃんご", "きょうはとうきょうでかいぎがある"]
    {
        let analysis = analyze(&data.lexicon, reading, &data.connection, &NoPreference).unwrap();
        assert_eq!(
            analysis.candidate_count(0),
            analysis.candidates[0].len(),
            "{reading}"
        );
    }
    let analysis = analyze(&data.lexicon, "にゃんご", &data.connection, &NoPreference).unwrap();
    assert_eq!(analysis.candidate_count(1), analysis.candidates[1].len());
}

#[test]
fn whole_analysis_can_be_switched_to_kana() {
    let data = data();
    let mut keiki = analyze(&data.lexicon, "けいき", &data.connection, &NoPreference).unwrap();
    assert!(keiki.choose_kana(&data.lexicon, 0, KanaStyle::Katakana));
    assert_eq!(keiki.text(&data.lexicon, Profile::Kyu), "ケイキ");

    let mut single =
        analyze_single(&data.lexicon, "にゃんご", &data.connection, &NoPreference).unwrap();
    assert_eq!(single.segment_count(), 1);
    assert!(single.choose_kana(&data.lexicon, 0, KanaStyle::Katakana));
    assert_eq!(single.text(&data.lexicon, Profile::Kyu), "ニャンゴ");
    assert!(single.choose_kana(&data.lexicon, 0, KanaStyle::Hiragana));
    assert_eq!(single.text(&data.lexicon, Profile::Kyu), "にやんご");
}

#[test]
fn boundary_resize_clamps_at_the_edges() {
    let data = data();
    let mut analysis = analyze(
        &data.lexicon,
        "きょうとうきょう",
        &data.connection,
        &NoPreference,
    )
    .unwrap();
    analysis.current = 1;
    resize(&mut analysis, 1);
    resize(&mut analysis, -1);
    assert_eq!(
        (analysis.segments[1].begin, analysis.segments[1].end),
        (9, 24)
    );

    let mut analysis = analyze(&data.lexicon, "きょうは", &data.connection, &NoPreference).unwrap();
    assert_eq!(analysis.segment_count(), 2);
    analysis.current = 0;
    resize(&mut analysis, 1);
    assert_eq!(analysis.segment_count(), 1);
    assert_eq!(
        (analysis.segments[0].begin, analysis.segments[0].end),
        (0, 12)
    );
    assert_eq!(analysis.text(&data.lexicon, Profile::Kyu), "教派");

    let mut analysis = analyze(&data.lexicon, "たしかに", &data.connection, &NoPreference).unwrap();
    assert_eq!(analysis.segment_count(), 2);
    analysis.current = 1;
    resize(&mut analysis, -1);
    assert_eq!(
        (analysis.segments[1].begin, analysis.segments[1].end),
        (9, 12)
    );
}

#[test]
fn desyou_becomes_desou_in_historical_profiles() {
    let cases = [
        ("iikibundesyou", "いい氣分でせう", "いい気分でせう"),
        ("soudesyou", "さうでせう", "さうでせう"),
        ("doudesyouka", "どうでせうか", "どうでせうか"),
        ("nandesyou", "なんでせう", "なんでせう"),
        ("desyoune", "でせうね", "でせうね"),
        ("ikimasyou", "いきませう", "いきませう"),
        ("sousimasyou", "さうしませう", "さうしませう"),
        ("soudarou", "さうだらう", "さうだらう"),
        ("soudattadesyou", "さうだつたでせう", "さうだつたでせう"),
    ];
    for (input, kyu, maruya) in cases {
        assert_eq!(convert(input, Profile::Kyu), kyu, "{input}");
        assert_eq!(convert(input, Profile::Maruya), maruya, "{input}");
    }
}

#[test]
fn desyou_keeps_the_modern_forms_in_gendai() {
    let cases = [
        ("iikibundesyou", "いい気分でしょう"),
        ("soudesyou", "そうでしょう"),
        ("doudesyouka", "どうでしょうか"),
        ("nandesyou", "なんでしょう"),
        ("desyoune", "でしょうね"),
        ("ikimasyou", "いきましょう"),
        ("sousimasyou", "そうしましょう"),
        ("soudarou", "そうだろう"),
        ("soudattadesyou", "そうだったでしょう"),
    ];
    for (input, gendai) in cases {
        assert_eq!(convert(input, Profile::Gendai), gendai, "{input}");
    }
}

#[test]
fn syou_in_ordinary_words_keeps_its_kana() {
    let cases = [
        ("siyou", "使用", "使用"),
        ("syoujou", "症狀", "症状"),
        ("syougaku", "小學", "小学"),
        ("syoukai", "紹介", "紹介"),
        ("syouganai", "しやうがない", "しようがない"),
        (
            "sinpaidesyouganai",
            "心配でしやうがない",
            "心配でしようがない",
        ),
    ];
    for (input, kyu, maruya) in cases {
        assert_eq!(convert(input, Profile::Kyu), kyu, "{input}");
        assert_eq!(convert(input, Profile::Maruya), maruya, "{input}");
    }
}
