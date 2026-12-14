use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(name: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("mnext-words-{}-{name}-{stamp}", std::process::id()));
    fs::create_dir_all(&path).unwrap();
    path
}

fn empty_forms() -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"MNXF");
    for value in [1u32, 0, 0, 28, 28, 28] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

fn run(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mnext"))
        .arg("--data")
        .arg(directory)
        .args(arguments)
        .output()
        .unwrap()
}

fn first_line(output: &Output) -> String {
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines().next().unwrap_or("").to_string()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

#[test]
fn add_convert_remove_convert_through_the_cli() {
    let directory = temp_dir("roundtrip");
    fs::write(directory.join("forms.bin"), empty_forms()).unwrap();

    let add = run(&directory, &["word", "add", "たろう", "太郎"]);
    assert!(
        add.status.success(),
        "{}",
        String::from_utf8_lossy(&add.stderr)
    );

    let converted = run(&directory, &["--plain", "conv", "tarou"]);
    assert_eq!(first_line(&converted), "太郎");

    let listed = run(&directory, &["word", "list"]);
    assert!(stdout(&listed).contains("たろう\t太郎"));

    let remove = run(&directory, &["word", "remove", "たろう", "太郎"]);
    assert!(remove.status.success());

    let after = run(&directory, &["--plain", "conv", "tarou"]);
    assert_eq!(first_line(&after), "タロウ");

    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn registered_words_use_the_existing_character_rules() {
    let directory = temp_dir("orthography");
    fs::write(directory.join("forms.bin"), empty_forms()).unwrap();
    fs::write(directory.join("chars.tsv"), "弁\t辯\t-\n").unwrap();

    let add = run(&directory, &["word", "add", "べんかい", "弁解"]);
    assert!(add.status.success());

    let kyu = run(
        &directory,
        &["--profile", "kyu", "--plain", "conv", "benkai"],
    );
    assert_eq!(first_line(&kyu), "辯解");

    let maruya = run(
        &directory,
        &["--profile", "maruya", "--plain", "conv", "benkai"],
    );
    assert_eq!(first_line(&maruya), "弁解");

    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn registered_words_use_the_written_rows_and_big_kana() {
    let directory = temp_dir("written-rows");
    fs::write(directory.join("forms.bin"), empty_forms()).unwrap();
    fs::write(
        directory.join("ortho.tsv"),
        "よ\t余\t名詞,代名詞\t余\t余\nじゃあ\tじゃあ\t\tぢゃあ\tぢゃあ\n",
    )
    .unwrap();
    fs::write(directory.join("chars.tsv"), "余\t餘\t-\n弁\t辯\t-\n").unwrap();

    let add = run(&directory, &["word", "add", "よ", "余"]);
    assert!(add.status.success());
    let kyu = run(&directory, &["--profile", "kyu", "--plain", "conv", "yo"]);
    assert_eq!(first_line(&kyu), "余");

    let add = run(&directory, &["word", "add", "じゃあ", "じゃあ"]);
    assert!(add.status.success());
    let kyu = run(&directory, &["--profile", "kyu", "--plain", "conv", "zyaa"]);
    assert_eq!(first_line(&kyu), "ぢやあ");

    let add = run(&directory, &["word", "add", "べんかい", "弁解"]);
    assert!(add.status.success());
    let kyu = run(
        &directory,
        &["--profile", "kyu", "--plain", "conv", "benkai"],
    );
    assert_eq!(first_line(&kyu), "辯解");

    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn registered_kanji_outside_the_character_table_stays_as_written() {
    let directory = temp_dir("kanji-written");
    fs::write(directory.join("forms.bin"), empty_forms()).unwrap();
    let ortho = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/ortho.tsv");
    fs::copy(ortho, directory.join("ortho.tsv")).unwrap();

    let add = run(&directory, &["word", "add", "きょう", "京"]);
    assert!(
        add.status.success(),
        "{}",
        String::from_utf8_lossy(&add.stderr)
    );

    let kyu = run(&directory, &["--profile", "kyu", "--plain", "conv", "kyou"]);
    assert_eq!(first_line(&kyu), "京");

    let maruya = run(
        &directory,
        &["--profile", "maruya", "--plain", "conv", "kyou"],
    );
    assert_eq!(first_line(&maruya), "京");

    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn adding_the_same_pair_overwrites_it() {
    let directory = temp_dir("overwrite");
    fs::write(directory.join("forms.bin"), empty_forms()).unwrap();

    run(&directory, &["word", "add", "たろう", "太郎"]);
    run(&directory, &["word", "add", "たろう", "太郎"]);

    let listed = run(&directory, &["word", "list"]);
    let text = stdout(&listed);
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("たろう"))
        .collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0], "たろう\t太郎\t太郎\t太郎");

    fs::remove_dir_all(&directory).unwrap();
}
