#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Japanese,
    Alphanumeric,
    Other,
}

fn kind(character: char) -> Kind {
    match character as u32 {
        0x3005 | 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF => {
            Kind::Japanese
        }
        _ if character.is_ascii_alphanumeric() => Kind::Alphanumeric,
        _ => Kind::Other,
    }
}

fn needs_space(left: Option<char>, right: Option<char>) -> bool {
    matches!(
        (left.map(kind), right.map(kind)),
        (Some(Kind::Japanese), Some(Kind::Alphanumeric))
            | (Some(Kind::Alphanumeric), Some(Kind::Japanese))
    )
}

pub fn commit(text: &str, before: &str, after: &str) -> String {
    let mut result = String::with_capacity(text.len() + 2);
    if needs_space(before.chars().next_back(), text.chars().next()) {
        result.push(' ');
    }
    result.push_str(text);
    if needs_space(text.chars().next_back(), after.chars().next()) {
        result.push(' ');
    }
    result
}

#[cfg(test)]
mod tests {
    use super::commit;
    use crate::capi::{mnext_free_string, mnext_spacing};
    use std::ffi::{CStr, CString};

    fn sentence(before: &str, text: &str, after: &str) -> String {
        format!("{before}{}{after}", commit(text, before, after))
    }

    #[test]
    fn japanese_and_alphanumeric_get_one_space() {
        assert_eq!(sentence("この", "IME", "は"), "この IME は");
        assert_eq!(sentence("IME", "は", ""), "IME は");
        assert_eq!(sentence("", "は", "IME"), "は IME");
        assert_eq!(sentence("漢字", "123", ""), "漢字 123");
    }

    #[test]
    fn punctuation_stays_attached() {
        assert_eq!(sentence("", "IME", "．"), "IME．");
        assert_eq!(sentence("この", "IME", "．"), "この IME．");
        assert_eq!(sentence("", "「", "IME"), "「IME");
        assert_eq!(sentence("", "IME", "」"), "IME」");
    }

    #[test]
    fn an_existing_space_is_not_doubled() {
        assert_eq!(sentence("この ", "IME", ""), "この IME");
        assert_eq!(sentence("", "IME", " は"), "IME は");
    }

    #[test]
    fn nothing_is_added_at_the_edges_of_the_text() {
        assert_eq!(sentence("", "IME", ""), "IME");
        assert_eq!(sentence("", "この", ""), "この");
    }

    #[test]
    fn c_api_returns_the_text_with_the_boundary_spaces() {
        let text = CString::new("IME").expect("cstring");
        let before = CString::new("この").expect("cstring");
        let after = CString::new("は").expect("cstring");
        let raw = mnext_spacing(text.as_ptr(), before.as_ptr(), after.as_ptr());
        let value = unsafe { CStr::from_ptr(raw) }.to_str().unwrap().to_string();
        assert_eq!(value, " IME ");
        unsafe { mnext_free_string(raw) };
    }

    #[test]
    fn c_api_without_surrounding_text_returns_the_text() {
        let text = CString::new("IME").expect("cstring");
        let raw = mnext_spacing(text.as_ptr(), std::ptr::null(), std::ptr::null());
        let value = unsafe { CStr::from_ptr(raw) }.to_str().unwrap().to_string();
        assert_eq!(value, "IME");
        unsafe { mnext_free_string(raw) };
    }
}
