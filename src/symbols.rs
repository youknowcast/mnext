use std::sync::OnceLock;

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
    use super::{is_key, key, names};

    #[test]
    fn keys_have_a_full_and_a_half_form() {
        assert_eq!(key(","), Some(("，", ",")));
        assert_eq!(key("["), Some(("「", "[")));
        assert_eq!(key("~"), Some(("〜", "~")));
        assert_eq!(key("a"), None);
        assert_eq!(key(",,"), None);
        assert!(is_key('{'));
        assert!(!is_key('a'));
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
