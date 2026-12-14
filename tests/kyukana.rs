use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use mnext::connection::Connection;
use mnext::convert::{best_path, word_surface, NoPreference};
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

#[test]
fn fixture_rows_convert_in_both_profiles() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/kyukana.tsv");
    let text = fs::read_to_string(path).expect("kyukana.tsv");
    let mut failures = Vec::new();
    let mut count = 0;
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 4, "{line}");
        let (section, input, kyu, maruya) = (fields[0], fields[1], fields[2], fields[3]);
        count += 1;
        let got_kyu = convert(input, Profile::Kyu);
        let got_maruya = convert(input, Profile::Maruya);
        if got_kyu != kyu {
            failures.push(format!("{section} {input}: kyu {got_kyu} / 期待 {kyu}"));
        }
        if got_maruya != maruya {
            failures.push(format!(
                "{section} {input}: maruya {got_maruya} / 期待 {maruya}"
            ));
        }
    }
    assert!(count > 0);
    assert!(
        failures.is_empty(),
        "{} 件\n{}",
        failures.len(),
        failures.join("\n")
    );
}
