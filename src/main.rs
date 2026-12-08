use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use mnext::connection::Connection;
use mnext::convert::{best_path, word_surface, NoContext, NoPreference, Scorer};
use mnext::lexicon::Lexicon;
use mnext::profile::Profile;
use mnext::romaji;

const USAGE: &str = "\
使い方: mnext [--profile gendai|kyu|maruya] [--data DIR] [--plain] conv ROMAJI
        mnext [--profile gendai|kyu|maruya] [--data DIR] [--plain] cand ROMAJI";

fn main() -> ExitCode {
    let mut profile = Profile::Kyu;
    let mut directory: Option<PathBuf> = None;
    let mut plain = false;
    let mut mode = "conv".to_string();
    let mut input: Option<String> = None;
    let mut arguments = std::env::args().skip(1);

    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--profile" | "-p" => match arguments.next() {
                Some(value) => match value.parse() {
                    Ok(parsed) => profile = parsed,
                    Err(message) => return fail(&message),
                },
                None => return fail("--profile の値がない"),
            },
            "--data" | "-d" => match arguments.next() {
                Some(value) => directory = Some(PathBuf::from(value)),
                None => return fail("--data の値がない"),
            },
            "--plain" => plain = true,
            "conv" | "cand" => mode = argument,
            other => input = Some(other.to_string()),
        }
    }

    let Some(input) = input else {
        return fail("入力がない");
    };
    let directory = directory.unwrap_or_else(default_data);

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
        show_candidates(&lexicon, &reading, profile)
    } else {
        show_conversion(&lexicon, &reading, profile, scorer)
    }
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

fn show_candidates(lexicon: &Lexicon, reading: &str, profile: Profile) -> ExitCode {
    let candidates = lexicon.candidates(reading, 0, reading.len());
    if candidates.is_empty() {
        eprintln!("候補がない: {reading}");
        return ExitCode::FAILURE;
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
