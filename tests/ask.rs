use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("mnext-ask-cli-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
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

fn run(directory: &Path, command: &str, input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mnext"))
        .arg("--data")
        .arg(directory)
        .args(["--command", command])
        .args(["--text", "tarou"])
        .arg("ask")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn a_fake_command_answer_is_applied_to_words_tsv_with_y() {
    let directory = temp_dir("apply");
    fs::write(directory.join("forms.bin"), empty_forms()).unwrap();

    let fake = "cat >/dev/null; printf '判定: 修正\\n対象: 太郎\\n読み: たろう\\n現代: 太郎\\n現在: タロウ\\n旧字旧仮名: 太郎\\n丸谷式: 太郎\\n種類: 語\\n根拠: 人名\\n'";
    let output = run(&directory, fake, "y\n");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("判定: 修正"), "{stdout}");
    assert!(stdout.contains("太郎"), "{stdout}");

    let words = fs::read_to_string(directory.join("words.tsv")).unwrap();
    assert!(words.contains("たろう\t太郎\t太郎\t太郎"), "{words}");

    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn an_explicit_state_file_is_read() {
    let directory = temp_dir("state");
    fs::write(directory.join("forms.bin"), empty_forms()).unwrap();
    let state = directory.join("snapshot.tsv");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    fs::write(
        &state,
        format!(
            "# mnext state 1\ntime\t{now}\nprofile\tgendai\neisu\t0\nbuffer\tyosasou\nreading\tよさそう\ntext\t良さそう\nsegment\tよさそう\t良さそう\t良ささう\t良ささう\n"
        ),
    )
    .unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_mnext"))
        .arg("--data")
        .arg(&directory)
        .args(["--command", "cat >/dev/null; printf '判定: OK\\n'"])
        .args(["--state", state.to_str().unwrap()])
        .arg("ask")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("入力: よさそう"), "{stdout}");
    assert!(stdout.contains("mnext の出力: 良さそう"), "{stdout}");

    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_rule_answer_is_saved_as_a_proposal_instead_of_applied() {
    let directory = temp_dir("rule");
    fs::write(directory.join("forms.bin"), empty_forms()).unwrap();

    let fake = "cat >/dev/null; printf '判定: 修正\\n種類: 規則\\n根拠: 連濁の規則\\n'";
    let output = run(&directory, fake, "y\n");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!directory.join("words.tsv").exists());
    let proposals = directory.join("local").join("proposals");
    let entries: Vec<_> = fs::read_dir(proposals).unwrap().collect();
    assert_eq!(entries.len(), 1);

    fs::remove_dir_all(&directory).unwrap();
}
