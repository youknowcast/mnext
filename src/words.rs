use std::fs;
use std::io;
use std::path::Path;

pub const COST: u32 = 100;
pub const LID: u16 = 1851;
pub const RID: u16 = 1851;

const LEARNED_COST: u32 = 8_000;
const FIRST_LEARNED_COST_PER_CHAR: u32 = 1_700;

const HEADER: &str = "# reading\tmodern\tkyu\tmaruya\n";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserWord {
    pub reading: String,
    pub modern: String,
    pub kyu: String,
    pub maruya: String,
}

pub fn learned_cost(reading: &str, count: u32) -> u32 {
    if count > 1 {
        LEARNED_COST
    } else {
        LEARNED_COST.max(reading.chars().count() as u32 * FIRST_LEARNED_COST_PER_CHAR)
    }
}

pub fn load(path: &Path) -> Vec<UserWord> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines().filter_map(parse).collect()
}

pub fn save(path: &Path, words: &[UserWord]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = String::from(HEADER);
    for word in words {
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            word.reading, word.modern, word.kyu, word.maruya
        ));
    }
    fs::write(path, text)
}

pub fn add(words: &mut Vec<UserWord>, reading: &str, modern: &str, kyu: &str, maruya: &str) {
    let new = UserWord {
        reading: reading.to_string(),
        modern: modern.to_string(),
        kyu: kyu.to_string(),
        maruya: maruya.to_string(),
    };
    match words
        .iter_mut()
        .find(|word| word.reading == reading && word.modern == modern)
    {
        Some(existing) => *existing = new,
        None => words.push(new),
    }
}

pub fn remove(words: &mut Vec<UserWord>, reading: &str, modern: &str) -> bool {
    let before = words.len();
    words.retain(|word| word.reading != reading || word.modern != modern);
    words.len() != before
}

fn parse(line: &str) -> Option<UserWord> {
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let mut fields = line.split('\t');
    let (Some(reading), Some(modern), Some(kyu), Some(maruya)) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return None;
    };
    if reading.is_empty() || modern.is_empty() {
        return None;
    }
    Some(UserWord {
        reading: reading.to_string(),
        modern: modern.to_string(),
        kyu: if kyu.is_empty() || kyu == "-" {
            modern.to_string()
        } else {
            kyu.to_string()
        },
        maruya: if maruya.is_empty() || maruya == "-" {
            modern.to_string()
        } else {
            maruya.to_string()
        },
    })
}

#[cfg(test)]
mod tests {
    use super::{add, remove, UserWord};

    fn word(reading: &str, modern: &str, kyu: &str) -> UserWord {
        UserWord {
            reading: reading.to_string(),
            modern: modern.to_string(),
            kyu: kyu.to_string(),
            maruya: modern.to_string(),
        }
    }

    #[test]
    fn add_appends_and_overwrites_the_same_pair() {
        let mut words = Vec::new();
        add(&mut words, "たろう", "太郎", "たろう", "太郎");
        add(&mut words, "たろう", "太郎", "たらう", "たらう");
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].kyu, "たらう");
        assert_eq!(words[0].maruya, "たらう");
    }

    #[test]
    fn remove_drops_only_the_matching_pair() {
        let mut words = vec![word("たろう", "太郎", "たらう"), word("はな", "花", "はな")];
        assert!(remove(&mut words, "たろう", "太郎"));
        assert!(!remove(&mut words, "たろう", "太郎"));
        assert_eq!(words, vec![word("はな", "花", "はな")]);
    }
}
