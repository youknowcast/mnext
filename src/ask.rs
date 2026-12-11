use crate::profile::Profile;
use crate::state::Segment;
use crate::words;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const KEYS: [&str; 9] = [
    "判定",
    "対象",
    "読み",
    "現代",
    "現在",
    "旧字旧仮名",
    "丸谷式",
    "種類",
    "根拠",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    Fix,
    Hold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Word,
    Phrase,
    Rule,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub verdict: Verdict,
    pub target: String,
    pub reading: String,
    pub modern: String,
    pub current: String,
    pub kyu: String,
    pub maruya: String,
    pub kind: Option<Kind>,
    pub reason: Vec<String>,
    pub raw: String,
}

pub fn build_prompt(
    preface: &str,
    profile: Profile,
    input: &str,
    output: &str,
    segments: &[Segment],
) -> String {
    let mut prompt = String::new();
    if !preface.trim().is_empty() {
        prompt.push_str(preface.trim_end());
        prompt.push_str("\n\n");
    }
    prompt.push_str("## 今の入力\n");
    prompt.push_str(&format!("プロファイル: {}\n", profile.as_str()));
    prompt.push_str(&format!("入力: {input}\n"));
    prompt.push_str(&format!("mnext の出力: {output}\n"));
    prompt.push_str("\n## 文節\n");
    prompt.push_str("読み\t現代\t旧字旧仮名\t丸谷式\n");
    for segment in segments {
        prompt.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            segment.reading, segment.modern, segment.kyu, segment.maruya
        ));
    }
    prompt
}

pub fn parse_answer(input: &str) -> Option<Answer> {
    let mut verdict: Option<Verdict> = None;
    let mut target: Option<String> = None;
    let mut reading: Option<String> = None;
    let mut modern: Option<String> = None;
    let mut current: Option<String> = None;
    let mut kyu: Option<String> = None;
    let mut maruya: Option<String> = None;
    let mut kind: Option<Kind> = None;
    let mut reason: Vec<String> = Vec::new();
    let mut in_reason = false;

    for line in input.lines() {
        let Some((key, value)) = split_key(line) else {
            if in_reason && reason.len() < 3 {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with("```") {
                    in_reason = false;
                } else {
                    reason.push(trimmed.to_string());
                }
            }
            continue;
        };

        let first = match key {
            "判定" => verdict.is_none(),
            "対象" => target.is_none(),
            "読み" => reading.is_none(),
            "現代" => modern.is_none(),
            "現在" => current.is_none(),
            "旧字旧仮名" => kyu.is_none(),
            "丸谷式" => maruya.is_none(),
            "種類" => kind.is_none(),
            "根拠" => reason.is_empty(),
            _ => false,
        };
        in_reason = false;
        if !first {
            continue;
        }

        match key {
            "判定" => verdict = verdict_of(value),
            "対象" => target = Some(value.to_string()),
            "読み" => reading = Some(value.to_string()),
            "現代" => modern = Some(value.to_string()),
            "現在" => current = Some(value.to_string()),
            "旧字旧仮名" => kyu = Some(value.to_string()),
            "丸谷式" => maruya = Some(value.to_string()),
            "種類" => kind = kind_of(value),
            "根拠" => {
                if !value.is_empty() {
                    reason.push(value.to_string());
                }
                in_reason = true;
            }
            _ => {}
        }
    }

    Some(Answer {
        verdict: verdict?,
        target: target.unwrap_or_default(),
        reading: reading.unwrap_or_default(),
        modern: modern.unwrap_or_default(),
        current: current.unwrap_or_default(),
        kyu: kyu.unwrap_or_default(),
        maruya: maruya.unwrap_or_default(),
        kind,
        reason,
        raw: input.to_string(),
    })
}

fn split_key(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim_start_matches(|character: char| {
        character.is_whitespace()
            || character == '-'
            || character == '*'
            || character == '`'
            || character == '#'
    });
    for key in KEYS {
        let Some(rest) = trimmed.strip_prefix(key) else {
            continue;
        };
        let rest = rest.trim_start();
        let value = rest.strip_prefix(':').or_else(|| rest.strip_prefix('：'))?;
        return Some((key, value.trim()));
    }
    None
}

fn verdict_of(value: &str) -> Option<Verdict> {
    match value.trim().trim_end_matches(['.', '。']) {
        "OK" | "ok" | "ＯＫ" => Some(Verdict::Ok),
        "修正" => Some(Verdict::Fix),
        "保留" => Some(Verdict::Hold),
        _ => None,
    }
}

fn kind_of(value: &str) -> Option<Kind> {
    match value.trim() {
        "語" => Some(Kind::Word),
        "語句" => Some(Kind::Phrase),
        "規則" => Some(Kind::Rule),
        _ => None,
    }
}

pub fn apply_word(directory: &Path, answer: &Answer) -> io::Result<()> {
    if answer.reading.is_empty() || answer.modern.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "読みか現代の表記がない",
        ));
    }
    let path = directory.join("words.tsv");
    let mut entries = words::load(&path);
    let kyu = form(&answer.kyu, &answer.modern);
    let maruya = form(&answer.maruya, &answer.modern);
    words::add(&mut entries, &answer.reading, &answer.modern, kyu, maruya);
    words::save(&path, &entries)
}

fn form<'a>(value: &'a str, modern: &'a str) -> &'a str {
    if value.is_empty() {
        modern
    } else {
        value
    }
}

pub fn save_proposal(
    directory: &Path,
    input: &str,
    output: &str,
    answer: &Answer,
    now: u64,
) -> io::Result<PathBuf> {
    let path = directory
        .join("local")
        .join("proposals")
        .join(format!("{now}.md"));
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = format!(
        "# mnext ask 提案\n\n- 日時: {now}\n- 入力: {input}\n- mnext の出力: {output}\n\n## 回答\n\n{}\n",
        answer.raw
    );
    fs::write(&path, text)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::{apply_word, build_prompt, parse_answer, save_proposal, Kind, Verdict};
    use crate::profile::Profile;
    use crate::state::Segment;
    use crate::words;
    use std::path::PathBuf;

    fn segment(reading: &str, modern: &str, kyu: &str, maruya: &str) -> Segment {
        Segment {
            reading: reading.to_string(),
            modern: modern.to_string(),
            kyu: kyu.to_string(),
            maruya: maruya.to_string(),
        }
    }

    fn answer(reading: &str, modern: &str, kyu: &str, maruya: &str) -> super::Answer {
        parse_answer(&format!(
            "判定: 修正\n対象: {modern}\n読み: {reading}\n現代: {modern}\n現在: {modern}\n旧字旧仮名: {kyu}\n丸谷式: {maruya}\n種類: 語\n根拠: テスト\n"
        ))
        .expect("answer")
    }

    fn temp_dir(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("mnext-ask-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("temp dir");
        directory
    }

    #[test]
    fn a_prompt_holds_the_profile_input_output_and_segments() {
        let prompt = build_prompt(
            "前置き",
            Profile::Kyu,
            "よささう",
            "よささう",
            &[segment("よささう", "よさそう", "よささう", "よささう")],
        );
        assert!(prompt.starts_with("前置き"));
        assert!(prompt.contains("プロファイル: kyu"));
        assert!(prompt.contains("入力: よささう"));
        assert!(prompt.contains("mnext の出力: よささう"));
        assert!(prompt.contains("読み\t現代\t旧字旧仮名\t丸谷式"));
        assert!(prompt.contains("よささう\tよさそう\tよささう\tよささう"));
    }

    #[test]
    fn an_answer_with_a_full_width_colon_and_a_fence_is_parsed() {
        let text = "\
```text
判定：修正
対象：よささう
読み：よささう
現代：よさそう
現在：よささう
旧字旧仮名：よささう
丸谷式：よささう
種類：語
根拠：用例が多い
```
";
        let answer = parse_answer(text).expect("answer");
        assert_eq!(answer.verdict, Verdict::Fix);
        assert_eq!(answer.kind, Some(Kind::Word));
        assert_eq!(answer.target, "よささう");
        assert_eq!(answer.reading, "よささう");
        assert_eq!(answer.modern, "よさそう");
        assert_eq!(answer.reason, vec!["用例が多い"]);
    }

    #[test]
    fn a_missing_verdict_rejects_the_answer_and_missing_lines_stay_empty() {
        assert!(parse_answer("対象: よささう\n").is_none());
        let answer = parse_answer("判定: OK\n").expect("answer");
        assert_eq!(answer.verdict, Verdict::Ok);
        assert!(answer.target.is_empty());
        assert_eq!(answer.kind, None);
    }

    #[test]
    fn only_the_first_occurrence_of_each_key_is_read() {
        let text = "判定: 保留\n判定: 修正\n種類: 規則\n種類: 語\n";
        let answer = parse_answer(text).expect("answer");
        assert_eq!(answer.verdict, Verdict::Hold);
        assert_eq!(answer.kind, Some(Kind::Rule));
    }

    #[test]
    fn applying_a_word_adds_then_replaces_the_same_pair() {
        let directory = temp_dir("apply");
        let first = answer("よささう", "よさそう", "よささう", "よささう");
        apply_word(&directory, &first).expect("apply");
        let second = answer("よささう", "よさそう", "よささふ", "よささう");
        apply_word(&directory, &second).expect("apply");
        let entries = words::load(&directory.join("words.tsv"));
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kyu, "よささふ");
        std::fs::remove_dir_all(&directory).expect("cleanup");
    }

    #[test]
    fn a_rule_proposal_is_written_with_the_input_and_answer() {
        let directory = temp_dir("proposal");
        let answer = parse_answer("判定: 修正\n種類: 規則\n根拠: 連濁の規則\n").expect("answer");
        let path =
            save_proposal(&directory, "よささう", "よささう", &answer, 123).expect("proposal");
        assert_eq!(
            path,
            directory.join("local").join("proposals").join("123.md")
        );
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(text.contains("よささう"));
        assert!(text.contains("連濁の規則"));
        assert!(text.contains("123"));
        std::fs::remove_dir_all(&directory).expect("cleanup");
    }
}
