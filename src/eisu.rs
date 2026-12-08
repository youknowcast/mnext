pub fn character(key: u32) -> Option<char> {
    if (0x20..=0x7e).contains(&key) {
        char::from_u32(key)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capi::{mnext_eisu_character, mnext_free_string};
    use crate::romaji;
    use std::ffi::CStr;

    #[test]
    fn printable_ascii_passes_through() {
        for key in 0x20..=0x7e {
            assert_eq!(character(key), char::from_u32(key), "{key:#x}");
        }
        assert_eq!(character(0x1f), None);
        assert_eq!(character(0x7f), None);
        assert_eq!(character(0xff0d), None);
        assert_eq!(character(0x3042), None);
    }

    #[test]
    fn eisu_keeps_the_ascii_text() {
        let typed: String = "hello, world! 123"
            .chars()
            .map(|value| character(value as u32).expect("printable ascii"))
            .collect();
        assert_eq!(typed, "hello, world! 123");
        assert_ne!(romaji::to_kana(&typed), typed);
    }

    #[test]
    fn c_api_returns_only_printable_ascii() {
        for key in [b' ' as u32, b'h' as u32, b'!' as u32, b'9' as u32] {
            let raw = mnext_eisu_character(key);
            let value = unsafe { CStr::from_ptr(raw) }.to_str().unwrap().to_string();
            assert_eq!(value, char::from_u32(key).unwrap().to_string());
            unsafe { mnext_free_string(raw) };
        }
        assert!(mnext_eisu_character(0xff0d).is_null());
    }
}
