pub const COST_PER_CHAR: u32 = 10_000;
pub const GENERAL_NOUN_LID: u16 = 1851;
pub const GENERAL_NOUN_RID: u16 = 1851;

pub fn surface(reading: &str) -> String {
    reading.chars().map(to_katakana).collect()
}

pub fn hiragana(reading: &str) -> String {
    reading.chars().map(to_hiragana).collect()
}

pub fn is_kana(value: char) -> bool {
    matches!(
        value,
        '\u{3041}'..='\u{3096}' | '\u{309d}'..='\u{309f}' | '\u{30a1}'..='\u{30fa}' | '\u{30fc}'..='\u{30ff}'
    )
}

fn to_katakana(value: char) -> char {
    match value {
        '\u{3041}'..='\u{3096}' | '\u{309d}'..='\u{309e}' => {
            char::from_u32(value as u32 + 0x60).unwrap_or(value)
        }
        _ => value,
    }
}

fn to_hiragana(value: char) -> char {
    match value {
        '\u{30a1}'..='\u{30f6}' | '\u{30fd}'..='\u{30fe}' => {
            char::from_u32(value as u32 - 0x60).unwrap_or(value)
        }
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::{hiragana, is_kana, surface};

    #[test]
    fn kana_becomes_katakana() {
        assert_eq!(surface("ずずず"), "ズズズ");
        assert_eq!(surface("ゔ"), "ヴ");
        assert_eq!(surface("ゎ"), "ヮ");
    }

    #[test]
    fn other_characters_pass_through() {
        assert_eq!(surface("1b2"), "1b2");
        assert_eq!(surface("あ1b2"), "ア1b2");
        assert_eq!(surface("ッ"), "ッ");
    }

    #[test]
    fn katakana_becomes_hiragana() {
        assert_eq!(hiragana("ニャンゴ"), "にゃんご");
        assert_eq!(hiragana("にゃんご"), "にゃんご");
        assert_eq!(hiragana("1b2"), "1b2");
    }

    #[test]
    fn kana_is_detected() {
        assert!(is_kana('に'));
        assert!(is_kana('ン'));
        assert!(!is_kana('1'));
        assert!(!is_kana(','));
    }
}
