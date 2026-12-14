use std::path::PathBuf;
use std::sync::OnceLock;

use mnext::connection::Connection;
use mnext::convert::{best_path, word_surface, NoPreference};
use mnext::lexicon::Lexicon;
use mnext::markedness::Projection;
use mnext::profile::Profile;
use mnext::romaji;

fn data_directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")
}

fn connection() -> &'static Connection {
    static CONNECTION: OnceLock<Connection> = OnceLock::new();
    CONNECTION.get_or_init(|| {
        Connection::load(&data_directory().join("connection.bin")).expect("connection.bin")
    })
}

fn default_lexicon() -> &'static Lexicon {
    static LEXICON: OnceLock<Lexicon> = OnceLock::new();
    LEXICON.get_or_init(|| {
        Lexicon::load_without_user_words(&data_directory().join("forms.bin"), Projection::default())
            .expect("forms.bin")
    })
}

fn temp_directory(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("mnext-markedness-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("temp dir");
    directory
}

fn projection(name: &str, config: &str) -> Projection {
    let directory = temp_directory(name);
    for file in ["chars.tsv", "markedness.tsv"] {
        std::fs::copy(data_directory().join(file), directory.join(file)).expect("copy table");
    }
    std::fs::write(directory.join("config.tsv"), config).expect("config.tsv");
    Projection::load(&directory)
}

fn variant(name: &str, config: &str) -> Lexicon {
    Lexicon::load_without_user_words(
        &data_directory().join("forms.bin"),
        projection(name, config),
    )
    .expect("forms.bin")
}

fn convert(lexicon: &Lexicon, input: &str, profile: Profile) -> String {
    let reading = romaji::to_kana(input);
    let path = best_path(lexicon, &reading, connection(), &NoPreference).expect("path");
    path.iter()
        .map(|segment| {
            word_surface(
                lexicon,
                segment.word,
                &reading[segment.begin..segment.end],
                profile,
            )
        })
        .collect()
}

fn candidate_words(lexicon: &Lexicon, reading: &str) -> Vec<String> {
    lexicon
        .candidates(reading, 0, reading.len())
        .iter()
        .map(|index| lexicon.entry(*index).modern.to_string())
        .collect()
}

#[test]
fn default_settings_keep_the_current_surfaces() {
    let lexicon = default_lexicon();
    assert_eq!(convert(lexicon, "kibun", Profile::Kyu), "氣分");
    assert_eq!(convert(lexicon, "omou", Profile::Kyu), "思ふ");
    assert_eq!(convert(lexicon, "souiu", Profile::Kyu), "さういふ");

    let words = candidate_words(lexicon, "きかい");
    assert_eq!(&words[..2], ["機会", "機械"]);
}

#[test]
fn avoid_high_reverts_the_high_character() {
    let lexicon = variant("avoid-high", "profile\tkyu\nmarkedness\tavoidHigh\n");
    assert_eq!(convert(&lexicon, "kibun", Profile::Kyu), "気分");
    assert_eq!(convert(&lexicon, "rekishi", Profile::Kyu), "歷史");
    assert_eq!(convert(&lexicon, "omou", Profile::Kyu), "思ふ");
    assert_eq!(convert(&lexicon, "souiu", Profile::Kyu), "さういふ");
    assert_eq!(
        convert(&lexicon, "souiubenkai", Profile::Kyu),
        "さういふ辯解"
    );

    let words = candidate_words(&lexicon, "きかい");
    assert_eq!(&words[..2], ["機会", "機械"]);
}

#[test]
fn balanced_keeps_the_high_and_unrated_characters_new() {
    let lexicon = variant("balanced", "profile\tkyu\nkanji\tbalanced\n");
    assert_eq!(convert(&lexicon, "kibun", Profile::Kyu), "気分");
    assert_eq!(convert(&lexicon, "rekishi", Profile::Kyu), "歴史");
    assert_eq!(convert(&lexicon, "gakumon", Profile::Kyu), "学問");
    assert_eq!(convert(&lexicon, "omou", Profile::Kyu), "思ふ");
    assert_eq!(convert(&lexicon, "souiu", Profile::Kyu), "さういふ");

    let words = candidate_words(&lexicon, "きかい");
    assert_eq!(&words[..2], ["機会", "機械"]);
}
