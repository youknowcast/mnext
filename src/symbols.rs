use std::str::FromStr;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Punctuation {
    CommaPeriod,
    Japanese,
}

impl Punctuation {
    pub fn as_str(self) -> &'static str {
        match self {
            Punctuation::CommaPeriod => "comma_period",
            Punctuation::Japanese => "japanese",
        }
    }

    pub fn code(self) -> i32 {
        match self {
            Punctuation::CommaPeriod => 0,
            Punctuation::Japanese => 1,
        }
    }

    pub fn from_code(value: i32) -> Self {
        match value {
            1 => Punctuation::Japanese,
            _ => Punctuation::CommaPeriod,
        }
    }

    pub fn comma(self) -> &'static str {
        match self {
            Punctuation::CommaPeriod => "，",
            Punctuation::Japanese => "、",
        }
    }

    pub fn period(self) -> &'static str {
        match self {
            Punctuation::CommaPeriod => "．",
            Punctuation::Japanese => "。",
        }
    }
}

impl FromStr for Punctuation {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "comma_period" => Ok(Punctuation::CommaPeriod),
            "japanese" => Ok(Punctuation::Japanese),
            other => Err(format!("知らない句読点: {other}")),
        }
    }
}

const KEYS: &[(char, &str, &str)] = &[
    ('!', "！", "!"),
    ('?', "？", "?"),
    ('(', "（", "("),
    (')', "）", ")"),
    ('[', "「", "["),
    (']', "」", "]"),
    ('{', "『", "{"),
    ('}', "』", "}"),
    (',', "，", ","),
    ('.', "．", "."),
    (':', "：", ":"),
    (';', "；", ";"),
    ('~', "〜", "~"),
    ('/', "・", "/"),
];

struct NameEntry {
    reading: &'static str,
    surfaces: Vec<&'static str>,
}

static NAMES: OnceLock<Vec<NameEntry>> = OnceLock::new();

pub fn key(span: &str) -> Option<(&'static str, &'static str)> {
    let mut characters = span.chars();
    let character = characters.next()?;
    if characters.next().is_some() {
        return None;
    }
    KEYS.iter()
        .find(|(key, _, _)| *key == character)
        .map(|(_, full, half)| (*full, *half))
}

pub fn is_key(character: char) -> bool {
    KEYS.iter().any(|(key, _, _)| *key == character)
}

pub fn full_width(character: char, punctuation: Punctuation) -> Option<&'static str> {
    match character {
        ',' => Some(punctuation.comma()),
        '.' => Some(punctuation.period()),
        _ => KEYS
            .iter()
            .find(|(key, _, _)| *key == character)
            .map(|(_, full, _)| *full),
    }
}

pub fn full_width_text(value: &str, punctuation: Punctuation) -> String {
    let mut result = String::with_capacity(value.len());
    for character in value.chars() {
        match full_width(character, punctuation) {
            Some(full) => result.push_str(full),
            None => result.push(character),
        }
    }
    result
}

pub fn is_literal(span: &str) -> bool {
    !span.is_empty()
        && (span.chars().all(|character| character.is_ascii_digit()) || key(span).is_some())
}

pub fn names(reading: &str) -> Option<&'static [&'static str]> {
    table()
        .iter()
        .find(|entry| entry.reading == reading)
        .map(|entry| entry.surfaces.as_slice())
}

fn table() -> &'static Vec<NameEntry> {
    NAMES.get_or_init(|| parse(include_str!("../data/symbols.tsv")))
}

fn parse(text: &'static str) -> Vec<NameEntry> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let reading = fields.next()?;
            let surfaces: Vec<&'static str> = fields.collect();
            if surfaces.is_empty() {
                return None;
            }
            Some(NameEntry { reading, surfaces })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{full_width_text, is_key, key, names, Punctuation};
    use crate::capi::{mnext_free_string, mnext_full_width};
    use std::ffi::{CStr, CString};

    #[test]
    fn keys_have_a_full_and_a_half_form() {
        assert_eq!(key(","), Some(("，", ",")));
        assert_eq!(key("["), Some(("「", "[")));
        assert_eq!(key("~"), Some(("〜", "~")));
        assert_eq!(key("/"), Some(("・", "/")));
        assert_eq!(key("a"), None);
        assert_eq!(key(",,"), None);
        assert!(is_key('{'));
        assert!(!is_key('a'));
    }

    #[test]
    fn full_width_follows_the_punctuation_setting() {
        assert_eq!(full_width_text("a/b", Punctuation::CommaPeriod), "a・b");
        assert_eq!(full_width_text("a,b.", Punctuation::CommaPeriod), "a，b．");
        assert_eq!(full_width_text("a,b.", Punctuation::Japanese), "a、b。");
        assert_eq!(
            full_width_text("かっこ[", Punctuation::Japanese),
            "かっこ「"
        );
    }

    #[test]
    fn c_api_full_width_follows_the_punctuation_setting() {
        let input = CString::new("a,b.").expect("cstring");
        for (code, expected) in [(0, "a，b．"), (1, "a、b。")] {
            let raw = mnext_full_width(input.as_ptr(), code);
            let value = unsafe { CStr::from_ptr(raw) }.to_str().unwrap().to_string();
            assert_eq!(value, expected);
            unsafe { mnext_free_string(raw) };
        }
    }

    #[test]
    fn names_come_from_the_table() {
        assert!(names("かっこ").unwrap().contains(&"（"));
        assert!(names("かぎ").unwrap().contains(&"「"));
        assert!(names("やじるし").unwrap().contains(&"→"));
        assert!(names("まる").unwrap().contains(&"○"));
        assert!(names("さんかく").unwrap().contains(&"△"));
        assert!(names("ほし").unwrap().contains(&"☆"));
        assert!(names("そろばん").is_none());
    }
}
