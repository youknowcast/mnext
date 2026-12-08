pub const COST_PER_CHAR: u32 = 10_000;
pub const GENERAL_NOUN_LID: u16 = 1851;
pub const GENERAL_NOUN_RID: u16 = 1851;

pub fn surface(reading: &str) -> String {
    reading.chars().map(to_katakana).collect()
}

fn to_katakana(value: char) -> char {
    match value {
        '\u{3041}'..='\u{3096}' | '\u{309d}'..='\u{309e}' => {
            char::from_u32(value as u32 + 0x60).unwrap_or(value)
        }
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::surface;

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
}
