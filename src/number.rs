#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Half,
    Full,
    KanjiDigit,
    KanjiNumber,
}

pub const STYLES: [Style; 4] = [
    Style::Half,
    Style::Full,
    Style::KanjiDigit,
    Style::KanjiNumber,
];

const KANJI: [char; 10] = ['〇', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
const UNITS: [&str; 4] = ["", "十", "百", "千"];
const GROUPS: [&str; 6] = ["", "万", "億", "兆", "京", "垓"];

pub fn surface(reading: &str, style: Style) -> String {
    match style {
        Style::Half => reading.to_string(),
        Style::Full => reading.chars().map(full_width).collect(),
        Style::KanjiDigit => reading.chars().map(kanji_digit).collect(),
        Style::KanjiNumber => {
            positional(reading).unwrap_or_else(|| reading.chars().map(kanji_digit).collect())
        }
    }
}

fn full_width(character: char) -> char {
    match character {
        '0'..='9' => char::from_u32(character as u32 - '0' as u32 + 0xff10).unwrap_or(character),
        _ => character,
    }
}

fn kanji_digit(character: char) -> char {
    match character {
        '0'..='9' => KANJI[character as usize - '0' as usize],
        _ => character,
    }
}

fn positional(reading: &str) -> Option<String> {
    let value: u64 = reading.parse().ok()?;
    if value == 0 {
        return Some("〇".to_string());
    }
    let mut groups = Vec::new();
    let mut rest = value;
    while rest > 0 {
        groups.push((rest % 10_000) as u32);
        rest /= 10_000;
    }
    let mut output = String::new();
    for (index, group) in groups.iter().enumerate().rev() {
        if *group == 0 {
            continue;
        }
        output.push_str(&group_text(*group));
        output.push_str(GROUPS.get(index).copied().unwrap_or(""));
    }
    Some(output)
}

fn group_text(value: u32) -> String {
    let mut output = String::new();
    for place in (0..4usize).rev() {
        let digit = (value / 10u32.pow(place as u32)) % 10;
        if digit == 0 {
            continue;
        }
        if digit != 1 || place == 0 {
            output.push(KANJI[digit as usize]);
        }
        output.push_str(UNITS[place]);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{surface, Style};

    #[test]
    fn half_and_full_keep_the_digits() {
        assert_eq!(surface("123", Style::Half), "123");
        assert_eq!(surface("123", Style::Full), "１２３");
        assert_eq!(surface("0", Style::Full), "０");
    }

    #[test]
    fn kanji_digit_maps_each_character() {
        assert_eq!(surface("123", Style::KanjiDigit), "一二三");
        assert_eq!(surface("105", Style::KanjiDigit), "一〇五");
    }

    #[test]
    fn kanji_number_uses_place_values() {
        assert_eq!(surface("123", Style::KanjiNumber), "百二十三");
        assert_eq!(surface("10", Style::KanjiNumber), "十");
        assert_eq!(surface("100", Style::KanjiNumber), "百");
        assert_eq!(surface("1000", Style::KanjiNumber), "千");
        assert_eq!(surface("1203", Style::KanjiNumber), "千二百三");
        assert_eq!(surface("10000", Style::KanjiNumber), "一万");
        assert_eq!(surface("100000000", Style::KanjiNumber), "一億");
        assert_eq!(surface("0", Style::KanjiNumber), "〇");
    }

    #[test]
    fn kanji_number_drops_leading_zeros() {
        assert_eq!(surface("007", Style::KanjiNumber), "七");
    }
}
