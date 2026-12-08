use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mnext::analysis::analyze;
use mnext::config::{Config, KEYS};
use mnext::connection::Connection;
use mnext::convert::{best_path, word_surface, NoContext, NoPreference, Scorer};
use mnext::lexicon::Lexicon;
use mnext::orthography;
use mnext::profile::Profile;
use mnext::romaji;
use mnext::words;

const USAGE: &str = "\
使い方: mnext [--profile gendai|kyu|maruya] [--data DIR] [--plain] conv ROMAJI
        mnext [--profile gendai|kyu|maruya] [--data DIR] [--plain] cand ROMAJI
        mnext [--data DIR] word add READING SURFACE
        mnext [--data DIR] word remove READING SURFACE
        mnext [--data DIR] word list
        mnext [--data DIR] config set KEY VALUE
        mnext [--data DIR] config get KEY
        mnext [--data DIR] config list";

fn main() -> ExitCode {
    let mut explicit_profile: Option<Profile> = None;
    let mut directory: Option<PathBuf> = None;
    let mut plain = false;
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
            "--plain" => plain = true,
            "conv" | "cand" | "word" | "config" => mode = argument,
            other => positionals.push(other.to_string()),
        }
    }

    let directory = directory.unwrap_or_else(default_data);
    let settings = Config::load(&directory.join("config.tsv"));
    let profile = explicit_profile.unwrap_or(settings.profile);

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

    let reading = romaji::to_kana(&input);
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
                    emit(&format!("{key}\t{value}"));
                }
            }
            ExitCode::SUCCESS
        }
        _ => fail("config の操作は set、get、list のいずれか"),
    }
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
