use crate::convert::Preference;
use crate::lexicon::Lexicon;
use crate::unknown;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub struct Learning {
    path: Option<PathBuf>,
    counts: BTreeMap<(String, String), u32>,
}

impl Learning {
    pub fn load(path: PathBuf) -> Self {
        let mut counts = BTreeMap::new();
        if let Ok(text) = fs::read_to_string(&path) {
            for line in text.lines() {
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let mut fields = line.split('\t');
                let (Some(reading), Some(modern), Some(count)) =
                    (fields.next(), fields.next(), fields.next())
                else {
                    continue;
                };
                if let Ok(value) = count.parse() {
                    counts.insert((reading.to_string(), modern.to_string()), value);
                }
            }
        }
        Learning {
            path: Some(path),
            counts,
        }
    }

    pub fn in_memory() -> Self {
        Learning {
            path: None,
            counts: BTreeMap::new(),
        }
    }

    pub fn words(&self) -> impl Iterator<Item = (&str, &str, u32)> {
        self.counts
            .iter()
            .map(|((reading, modern), &count)| (reading.as_str(), modern.as_str(), count))
    }

    pub fn record(&mut self, reading: &str, modern: &str) -> u32 {
        let count = self
            .counts
            .entry((reading.to_string(), modern.to_string()))
            .or_insert(0);
        *count += 1;
        let count = *count;
        self.save();
        count
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        let mut text = String::from("# reading\tmodern\tcount\n");
        for ((reading, modern), count) in &self.counts {
            text.push_str(&format!("{reading}\t{modern}\t{count}\n"));
        }
        let _ = fs::write(path, text);
    }
}

pub fn qualifies(lexicon: &Lexicon, reading: &str, modern: &str) -> bool {
    let characters: Vec<char> = reading.chars().collect();
    characters.len() >= 2
        && characters.iter().all(|&value| unknown::is_kana(value))
        && modern.chars().all(unknown::is_kana)
        && (modern == unknown::hiragana(reading) || modern == unknown::surface(reading))
        && !lexicon.has_word(reading, modern)
}

impl Preference for Learning {
    fn bonus(&self, reading: &str, modern: &str) -> u32 {
        let count = self
            .counts
            .get(&(reading.to_string(), modern.to_string()))
            .copied()
            .unwrap_or(0);
        count.min(3) * 1200
    }
}
