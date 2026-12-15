use std::path::PathBuf;
use std::sync::OnceLock;

use mnext::analysis::analyze;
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

fn analyzed(reading: &str) -> mnext::analysis::Analysis {
    let data = data();
    analyze(&data.lexicon, reading, &data.connection, &NoPreference).expect("変換できる読み")
}

#[test]
fn partial_commit_confirms_up_to_the_current_segment() {
    let data = data();
    let analysis = analyzed("そういうべんかいは");

    assert_eq!(analysis.segment_count(), 3);
    assert_eq!(analysis.segment_reading(0), "そういう");
    assert_eq!(
        analysis.text_through_current(&data.lexicon, Profile::Kyu),
        "さういふ"
    );
    assert_eq!(analysis.remaining_reading(), "べんかいは");

    let rest = analyze(
        &data.lexicon,
        analysis.remaining_reading(),
        &data.connection,
        &NoPreference,
    )
    .expect("残りを変換できる");
    assert_eq!(rest.text(&data.lexicon, Profile::Kyu), "辯解は");
}

#[test]
fn partial_commit_after_shifting_confirms_the_prefix() {
    let data = data();
    let mut analysis = analyzed("そういうべんかいは");
    analysis.shift(1);

    assert_eq!(
        analysis.text_through_current(&data.lexicon, Profile::Kyu),
        "さういふ辯解"
    );
    assert_eq!(analysis.remaining_reading(), "は");

    let rest = analyze(&data.lexicon, "は", &data.connection, &NoPreference).expect("は");
    assert_eq!(rest.text(&data.lexicon, Profile::Kyu), "は");
}

#[test]
fn reconversion_replaces_the_committed_surface() {
    let data = data();
    let reading = "こう";
    let committed = analyzed(reading).text(&data.lexicon, Profile::Kyu);
    assert_eq!(committed, "高");

    let mut again = analyzed(reading);
    let index = again.candidates[0]
        .iter()
        .position(|word| {
            word.index()
                .is_some_and(|index| data.lexicon.entry(index).modern == "項")
        })
        .expect("項");
    again.choose(&data.lexicon, &data.connection, &NoPreference, 0, index);
    let replacement = again.text(&data.lexicon, Profile::Kyu);

    assert_eq!(replacement, "項");
    assert_ne!(replacement, committed);
}

#[test]
fn reconversion_reflects_the_relearned_choice() {
    let data = data();
    let mut learning = Learning::in_memory();
    learning.record("こう", "項");

    let learned =
        analyze(&data.lexicon, "こう", &data.connection, &learning).expect("学習後に変換できる");
    assert_eq!(learned.text(&data.lexicon, Profile::Kyu), "項");
}
