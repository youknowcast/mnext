use crate::convert::Preference;
use crate::lexicon::Lexicon;
use crate::unknown;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub struct Learning {
    path: Option<PathBuf>,
    counts: HashMap<(String, String), u32>,
}

impl Learning {
    pub fn load(path: PathBuf) -> Self {
        let mut counts = HashMap::new();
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
            counts: HashMap::new(),
        }
    }

    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.counts
            .keys()
            .map(|(reading, modern)| (reading.as_str(), modern.as_str()))
    }

    pub fn record(&mut self, reading: &str, modern: &str) {
        *self
            .counts
            .entry((reading.to_string(), modern.to_string()))
            .or_insert(0) += 1;
        self.save();
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        let mut keys: Vec<&(String, String)> = self.counts.keys().collect();
        keys.sort();
        let mut text = String::from("# reading\tmodern\tcount\n");
        for key in keys {
            let count = self.counts[key];
            text.push_str(&format!("{}\t{}\t{}\n", key.0, key.1, count));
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

pub fn is_read_as_kana(reading: &str, modern: &str) -> bool {
    modern == unknown::hiragana(reading) || modern == unknown::surface(reading)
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
