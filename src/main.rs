use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use mnext::analysis::{analyze, analyze_input};
use mnext::ask::{self, Kind, Verdict};
use mnext::config::{Config, KEYS};
use mnext::connection::Connection;
use mnext::convert::{best_path, word_surface, NoContext, NoPreference, Scorer};
use mnext::lexicon::Lexicon;
use mnext::orthography;
use mnext::profile::Profile;
use mnext::romaji;
use mnext::state;
use mnext::words;

const USAGE: &str = "\
使い方: mnext [--profile gendai|kyu|maruya] [--data DIR] [--plain] conv ROMAJI
        mnext [--profile gendai|kyu|maruya] [--data DIR] [--plain] cand ROMAJI
        mnext [--data DIR] word add READING SURFACE
        mnext [--data DIR] word remove READING SURFACE
        mnext [--data DIR] word list
        mnext [--data DIR] config set KEY VALUE
        mnext [--data DIR] config get KEY
        mnext [--data DIR] config list
        mnext [--data DIR] [--profile gendai|kyu|maruya] [--text TEXT] [--state PATH] [--command CMD] ask";

fn main() -> ExitCode {
    let mut explicit_profile: Option<Profile> = None;
    let mut directory: Option<PathBuf> = None;
    let mut plain = false;
    let mut text: Option<String> = None;
    let mut state_file: Option<PathBuf> = None;
    let mut command: Option<String> = None;
    let mut mode = "conv".to_string();
    let mut arguments = std::env::args().skip(1);
    let mut positionals: Vec<String> = Vec::new();

    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--profile" | "-p" => match arguments.next() {
                Some(value) => match value.parse() {
                    Ok(parsed) => explicit_profile = Some(parsed),
                    Err(message) => return fail(&message),
                },
                None => return fail("--profile の値がない"),
            },
            "--data" | "-d" => match arguments.next() {
                Some(value) => directory = Some(PathBuf::from(value)),
                None => return fail("--data の値がない"),
            },
            "--text" => match arguments.next() {
                Some(value) => text = Some(value),
                None => return fail("--text の値がない"),
            },
            "--state" => match arguments.next() {
                Some(value) => state_file = Some(PathBuf::from(value)),
                None => return fail("--state の値がない"),
            },
            "--command" => match arguments.next() {
                Some(value) => command = Some(value),
                None => return fail("--command の値がない"),
            },
            "--plain" => plain = true,
            "conv" | "cand" | "word" | "config" | "ask" => mode = argument,
            other => positionals.push(other.to_string()),
        }
    }

    let directory = directory.unwrap_or_else(default_data);
    let settings = Config::load(&directory.join("config.tsv"));
    let profile = explicit_profile.unwrap_or(settings.profile);

    if mode == "ask" {
        return run_ask(
            text.as_deref(),
            command.as_deref(),
            explicit_profile,
            state_file.as_deref(),
            &directory,
        );
    }

    if mode == "word" {
        return run_word(&positionals, &directory);
    }

    if mode == "config" {
        return run_config(&positionals, &directory);
    }

    let Some(input) = positionals.first().cloned() else {
        return fail("入力がない");
    };

    let lexicon = match Lexicon::load(&directory.join("forms.bin")) {
        Ok(lexicon) => lexicon,
        Err(error) => return fail(&format!("forms.bin を読めない: {error}")),
    };

    let connection = if plain {
        None
    } else {
        match Connection::load(&directory.join("connection.bin")) {
            Ok(connection) => Some(connection),
            Err(error) => return fail(&format!("connection.bin を読めない: {error}")),
        }
    };
    let scorer: &dyn Scorer = match &connection {
        Some(value) => value,
        None => &NoContext,
    };

    let reading = analyze_input(&lexicon, &input, scorer, &NoPreference)
        .map(|analysis| analysis.reading)
        .unwrap_or_else(|| romaji::to_kana(&input));
    if mode == "cand" {
        show_candidates(&lexicon, &reading, profile, scorer)
    } else {
        show_conversion(&lexicon, &reading, profile, scorer)
    }
}

fn run_word(arguments: &[String], directory: &Path) -> ExitCode {
    let path = directory.join("words.tsv");
    let action = arguments.first().map(String::as_str);
    match action {
        Some("add") => {
            let (Some(reading), Some(modern)) = (arguments.get(1), arguments.get(2)) else {
                return fail("word add の読みと表記がない");
            };
            if !valid(reading) || !valid(modern) {
                return fail("読みと表記にタブか改行は使えない");
            }
            let (kyu, maruya) = orthography::derive(directory, reading, modern);
            let mut entries = words::load(&path);
            words::add(&mut entries, reading, modern, &kyu, &maruya);
            if let Err(error) = words::save(&path, &entries) {
                return fail(&format!("words.tsv を書けない: {error}"));
            }
            emit(&format!("追加: {reading} → {modern}"));
            emit(&format!("  旧字旧仮名: {kyu}"));
            emit(&format!("  丸谷式: {maruya}"));
            ExitCode::SUCCESS
        }
        Some("remove") => {
            let (Some(reading), Some(modern)) = (arguments.get(1), arguments.get(2)) else {
                return fail("word remove の読みと表記がない");
            };
            let mut entries = words::load(&path);
            if !words::remove(&mut entries, reading, modern) {
                eprintln!("登録がない: {reading} → {modern}");
                return ExitCode::FAILURE;
            }
            if let Err(error) = words::save(&path, &entries) {
                return fail(&format!("words.tsv を書けない: {error}"));
            }
            emit(&format!("削除: {reading} → {modern}"));
            ExitCode::SUCCESS
        }
        Some("list") => {
            let entries = words::load(&path);
            if entries.is_empty() {
                emit("登録はない");
                return ExitCode::SUCCESS;
            }
            for word in entries {
                emit(&format!(
                    "{}\t{}\t{}\t{}",
                    word.reading, word.modern, word.kyu, word.maruya
                ));
            }
            ExitCode::SUCCESS
        }
        _ => fail("word の操作は add、remove、list のいずれか"),
    }
}

fn run_config(arguments: &[String], directory: &Path) -> ExitCode {
    let path = directory.join("config.tsv");
    let action = arguments.first().map(String::as_str);
    match action {
        Some("set") => {
            let (Some(key), Some(value)) = (arguments.get(1), arguments.get(2)) else {
                return fail("config set のキーと値がない");
            };
            let mut config = Config::load(&path);
            if let Err(message) = config.set(key, value) {
                return fail(&message);
            }
            if let Err(error) = config.save(&path) {
                return fail(&format!("config.tsv を書けない: {error}"));
            }
            emit(&format!("{key}: {}", config.get(key).unwrap_or_default()));
            ExitCode::SUCCESS
        }
        Some("get") => {
            let Some(key) = arguments.get(1) else {
                return fail("config get のキーがない");
            };
            let config = Config::load(&path);
            match config.get(key) {
                Some(value) => {
                    emit(&value);
                    ExitCode::SUCCESS
                }
                None => fail(&format!("知らないキー: {key}")),
            }
        }
        Some("list") => {
            let config = Config::load(&path);
            for key in KEYS {
                if let Some(value) = config.get(key) {
                    if value.is_empty() {
                        continue;
                    }
                    emit(&format!("{key}\t{value}"));
                }
            }
            ExitCode::SUCCESS
        }
        _ => fail("config の操作は set、get、list のいずれか"),
    }
}

fn run_ask(
    text: Option<&str>,
    command: Option<&str>,
    explicit_profile: Option<Profile>,
    state_file: Option<&Path>,
    directory: &Path,
) -> ExitCode {
    let settings = Config::load(&directory.join("config.tsv"));
    let command = match command.filter(|value| !value.trim().is_empty()) {
        Some(value) => value.to_string(),
        None if !settings.ask_command.trim().is_empty() => settings.ask_command.clone(),
        None => {
            eprintln!("ask.command が未設定です");
            eprintln!("次のように設定してください:");
            eprintln!(
                "  mnext --data {} config set ask.command '<コマンド>'",
                directory.display()
            );
            return ExitCode::FAILURE;
        }
    };

    let (profile, input, output, segments) =
        match ask_input(text, explicit_profile, state_file, &settings, directory) {
            Ok(value) => value,
            Err(message) => return fail(&message),
        };

    let preface = std::fs::read_to_string(directory.join("ask-prompt.txt")).unwrap_or_default();
    let prompt = ask::build_prompt(&preface, profile, &input, &output, &segments);
    let reply = match run_ask_command(&command, &prompt) {
        Ok(value) => value,
        Err(message) => return fail(&message),
    };
    let Some(answer) = ask::parse_answer(&reply) else {
        eprintln!("回答を読めない:");
        eprintln!("{reply}");
        return ExitCode::FAILURE;
    };

    emit(&format!("入力: {input}"));
    emit(&format!("mnext の出力: {output}"));
    emit(&format!("判定: {}", verdict_label(answer.verdict)));
    if !answer.target.is_empty() {
        emit(&format!("対象: {}", answer.target));
    }
    if !answer.kyu.is_empty() || !answer.maruya.is_empty() {
        emit(&format!(
            "提案: 旧字旧仮名={} / 丸谷式={}",
            answer.kyu, answer.maruya
        ));
    }
    if !answer.reason.is_empty() {
        emit(&format!("根拠: {}", answer.reason.join(" / ")));
    }

    match answer.verdict {
        Verdict::Ok => {
            emit("そのまま");
            ExitCode::SUCCESS
        }
        Verdict::Hold => {
            emit("保留");
            ExitCode::SUCCESS
        }
        Verdict::Fix => match answer.kind {
            Some(Kind::Rule) => {
                let now = unix_seconds();
                match ask::save_proposal(directory, &input, &output, &answer, now) {
                    Ok(_) => {
                        emit(&format!("local/proposals/{now}.md に保存した"));
                        ExitCode::SUCCESS
                    }
                    Err(error) => fail(&format!("提案を書けない: {error}")),
                }
            }
            Some(Kind::Word) | Some(Kind::Phrase) => {
                if !confirm() {
                    emit("反映しない");
                    return ExitCode::SUCCESS;
                }
                if let Err(error) = ask::apply_word(directory, &answer) {
                    return fail(&format!("words.tsv を書けない: {error}"));
                }
                match convert_with_segments(directory, &answer.reading, profile) {
                    Ok((result, _)) => {
                        emit(&format!("反映: {result}"));
                        ExitCode::SUCCESS
                    }
                    Err(message) => fail(&message),
                }
            }
            None => {
                emit("種類がないため反映しない");
                ExitCode::SUCCESS
            }
        },
    }
}

fn ask_input(
    text: Option<&str>,
    explicit_profile: Option<Profile>,
    state_file: Option<&Path>,
    settings: &Config,
    directory: &Path,
) -> Result<(Profile, String, String, Vec<state::Segment>), String> {
    if let Some(text) = text {
        let profile = explicit_profile.unwrap_or(settings.profile);
        let reading = romaji::to_kana(text);
        let (output, segments) = convert_with_segments(directory, &reading, profile)?;
        return Ok((profile, reading, output, segments));
    }

    let path = match state_file {
        Some(path) => Some(path.to_path_buf()),
        None => state::path(),
    };
    if let Some(path) = path {
        if let Some(state) = state::State::load(&path) {
            if state.is_fresh(unix_seconds()) {
                let profile = explicit_profile.unwrap_or(state.profile);
                let input = if state.reading.is_empty() {
                    state.buffer.clone()
                } else {
                    state.reading.clone()
                };
                return Ok((profile, input, state.text.clone(), state.segments.clone()));
            }
        }
    }

    if let Some(text) = paste_primary() {
        let profile = explicit_profile.unwrap_or(settings.profile);
        let reading = romaji::to_kana(&text);
        let (output, segments) = convert_with_segments(directory, &reading, profile)?;
        return Ok((profile, reading, output, segments));
    }

    Err("入力がない。--text を渡すか、変換中の状態を作る".to_string())
}

fn paste_primary() -> Option<String> {
    let output = std::process::Command::new("wl-paste")
        .arg("--primary")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn convert_with_segments(
    directory: &Path,
    reading: &str,
    profile: Profile,
) -> Result<(String, Vec<state::Segment>), String> {
    let lexicon = Lexicon::load(&directory.join("forms.bin"))
        .map_err(|error| format!("forms.bin を読めない: {error}"))?;
    let connection = Connection::load(&directory.join("connection.bin")).ok();
    let scorer: &dyn Scorer = match &connection {
        Some(value) => value,
        None => &NoContext,
    };
    let Some(analysis) = analyze(&lexicon, reading, scorer, &NoPreference) else {
        return Ok((String::new(), Vec::new()));
    };
    let output = analysis.text(&lexicon, profile);
    let segments = (0..analysis.segment_count())
        .map(|index| state::Segment {
            reading: analysis.segment_reading(index).to_string(),
            modern: analysis.surface(&lexicon, index, Profile::Gendai),
            kyu: analysis.surface(&lexicon, index, Profile::Kyu),
            maruya: analysis.surface(&lexicon, index, Profile::Maruya),
        })
        .collect();
    Ok((output, segments))
}

fn run_ask_command(command: &str, prompt: &str) -> Result<String, String> {
    let mut child = std::process::Command::new("sh")
        .arg("-c")
        .arg(command)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|error| format!("ask.command を起動できない: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(prompt.as_bytes())
            .map_err(|error| format!("ask.command に書けない: {error}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("ask.command を待てない: {error}"))?;
    if !output.status.success() {
        return Err(format!("ask.command が失敗した: {}", output.status));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn confirm() -> bool {
    eprint!("words.tsv に反映しますか? [y/N]: ");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return false;
    }
    matches!(line.trim(), "y" | "Y" | "yes" | "Yes")
}

fn verdict_label(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Ok => "OK",
        Verdict::Fix => "修正",
        Verdict::Hold => "保留",
    }
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

fn valid(value: &str) -> bool {
    !value.is_empty()
        && !value
            .chars()
            .any(|value| value == '\t' || value == '\n' || value == '\r')
}

fn show_conversion(
    lexicon: &Lexicon,
    reading: &str,
    profile: Profile,
    scorer: &dyn Scorer,
) -> ExitCode {
    let Some(path) = best_path(lexicon, reading, scorer, &NoPreference) else {
        eprintln!("変換できない: {reading}");
        return ExitCode::FAILURE;
    };

    let text: String = path
        .iter()
        .map(|segment| {
            word_surface(
                lexicon,
                segment.word,
                &reading[segment.begin..segment.end],
                profile,
            )
        })
        .collect();
    emit(&text);

    for segment in &path {
        let span = &reading[segment.begin..segment.end];
        let chosen = word_surface(lexicon, segment.word, span, profile);
        match segment.word.index() {
            Some(index) => {
                let modern = lexicon.entry(index).modern;
                let all = lexicon.candidates(reading, segment.begin, segment.end);
                let mut candidates: Vec<&str> = all
                    .iter()
                    .take(5)
                    .map(|index| lexicon.entry(*index).modern)
                    .collect();
                if all.len() > candidates.len() {
                    candidates.push("…");
                }
                emit(&format!(
                    "  {modern} → {chosen}  ({})",
                    candidates.join(" / ")
                ));
            }
            None => emit(&format!("  {span} → {chosen}  (辞書にない)")),
        }
    }

    ExitCode::SUCCESS
}

fn show_candidates(
    lexicon: &Lexicon,
    reading: &str,
    profile: Profile,
    scorer: &dyn Scorer,
) -> ExitCode {
    let candidates = lexicon.candidates(reading, 0, reading.len());
    if candidates.is_empty() {
        let Some(analysis) = analyze(lexicon, reading, scorer, &NoPreference) else {
            eprintln!("候補がない: {reading}");
            return ExitCode::FAILURE;
        };
        emit(reading);
        for segment in 0..analysis.segment_count() {
            for candidate in 0..analysis.candidate_count(segment) {
                if let Some(surface) =
                    analysis.candidate_surface(lexicon, segment, candidate, profile)
                {
                    emit(&format!("  {surface}"));
                }
            }
        }
        return ExitCode::SUCCESS;
    }

    emit(reading);
    for index in candidates {
        let modern = lexicon.entry(index).modern;
        let chosen = lexicon.surface(index, profile);
        emit(&format!("  {modern} → {chosen}"));
    }

    ExitCode::SUCCESS
}

fn default_data() -> PathBuf {
    if let Ok(value) = std::env::var("MNNEXT_DATA") {
        return PathBuf::from(value);
    }
    let local = PathBuf::from("data");
    if local.join("forms.bin").is_file() {
        return local;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    eprintln!("{USAGE}");
    ExitCode::FAILURE
}

fn emit(line: &str) {
    let _ = writeln!(std::io::stdout(), "{line}");
}
