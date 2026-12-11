use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn data_dir(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("mnext-cli-config-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("temp dir");
    directory
}

fn mnext(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mnext"))
        .args(arguments)
        .env("MNNEXT_DATA", directory)
        .output()
        .expect("run mnext")
}

#[test]
fn cli_sets_gets_and_lists_config() {
    let directory = data_dir("round-trip");

    let output = mnext(&directory, &["config", "list"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "punctuation\tcomma_period\nprofile\tkyu\nspacing\ton\n"
    );

    let output = mnext(&directory, &["config", "set", "punctuation", "japanese"]);
    assert!(output.status.success());
    let output = mnext(&directory, &["config", "get", "punctuation"]);
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "japanese\n");

    let output = mnext(&directory, &["config", "set", "profile", "gendai"]);
    assert!(output.status.success());

    let saved = std::fs::read_to_string(directory.join("config.tsv")).expect("config.tsv");
    assert_eq!(
        saved,
        "punctuation\tjapanese\nprofile\tgendai\nspacing\ton\n"
    );

    let output = mnext(&directory, &["config", "set", "spacing", "off"]);
    assert!(output.status.success());
    let output = mnext(&directory, &["config", "get", "spacing"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "off\n");

    let output = mnext(&directory, &["config", "get", "unknown"]);
    assert!(!output.status.success());

    let output = mnext(&directory, &["config", "set", "punctuation", "unknown"]);
    assert!(!output.status.success());

    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn cli_sets_kanji_and_markedness() {
    let directory = data_dir("markedness");
    for (key, value) in [("kanji", "balanced"), ("markedness", "avoidHigh")] {
        let output = mnext(&directory, &["config", "set", key, value]);
        assert!(output.status.success(), "{key}");
        let output = mnext(&directory, &["config", "get", key]);
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            format!("{value}\n")
        );
    }

    let saved = std::fs::read_to_string(directory.join("config.tsv")).expect("config.tsv");
    assert!(saved.contains("kanji\tbalanced\n"), "{saved}");
    assert!(saved.contains("markedness\tavoidHigh\n"), "{saved}");

    assert!(!mnext(&directory, &["config", "set", "kanji", "unknown"])
        .status
        .success());
    assert!(
        !mnext(&directory, &["config", "set", "markedness", "unknown"])
            .status
            .success()
    );

    let _ = std::fs::remove_dir_all(&directory);
}
