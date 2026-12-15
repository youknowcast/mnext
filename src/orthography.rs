use std::collections::HashMap;
use std::fs;
use std::path::Path;

type Forms = (Option<String>, Option<String>);

pub fn derive(directory: &Path, reading: &str, modern: &str) -> (String, String) {
    Orthography::load(directory).derive(reading, modern)
}

pub struct Orthography {
    ortho: Ortho,
    chars: Chars,
}

impl Orthography {
    pub fn load(directory: &Path) -> Self {
        Orthography {
            ortho: read_ortho(&directory.join("ortho.tsv")),
            chars: read_chars(&directory.join("chars.tsv")),
        }
    }

    pub fn derive(&self, reading: &str, modern: &str) -> (String, String) {
        let key = (reading.to_string(), modern.to_string());
        let mut forms = self.ortho.by_key.get(&key).cloned().unwrap_or_default();
        if forms.0.is_none() && forms.1.is_none() {
            if let Some(surface) = self.ortho.by_surface.get(modern) {
                forms = surface.clone();
            }
        }

        let kyu = forms
            .0
            .unwrap_or_else(|| substitute(modern, &self.chars.kyu));
        let maruya = forms
            .1
            .unwrap_or_else(|| substitute(modern, &self.chars.maruya));
        (kyu, maruya)
    }
}

#[derive(Default)]
struct Ortho {
    by_key: HashMap<(String, String), Forms>,
    by_surface: HashMap<String, Forms>,
}

struct Chars {
    kyu: HashMap<char, char>,
    maruya: HashMap<char, char>,
}

fn read_ortho(path: &Path) -> Ortho {
    let mut ortho = Ortho::default();
    let Ok(text) = fs::read_to_string(path) else {
        return ortho;
    };
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if line.is_empty() || line.starts_with('#') || fields.len() < 5 {
            continue;
        }
        let (reading, modern, pos) = (fields[0], fields[1], fields[2]);
        let forms = (optional(fields[3]), optional(fields[4]));
        if reading == "*" {
            ortho.by_surface.entry(modern.to_string()).or_insert(forms);
        } else if pos.is_empty() || pos.starts_with("名詞") {
            ortho
                .by_key
                .entry((reading.to_string(), modern.to_string()))
                .or_insert(forms);
        }
    }
    ortho
}

fn read_chars(path: &Path) -> Chars {
    let mut chars = Chars {
        kyu: HashMap::new(),
        maruya: HashMap::new(),
    };
    let Ok(text) = fs::read_to_string(path) else {
        return chars;
    };
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if line.is_empty() || line.starts_with('#') || fields.len() < 3 {
            continue;
        }
        let Some(value) = fields[0].chars().next() else {
            continue;
        };
        if let Some(mapped) = single(fields[1]) {
            chars.kyu.insert(value, mapped);
        }
        if let Some(mapped) = single(fields[2]) {
            chars.maruya.insert(value, mapped);
        }
    }
    chars
}

fn single(value: &str) -> Option<char> {
    if value.is_empty() || value == "-" {
        return None;
    }
    let mut chars = value.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(first)
}

fn optional(value: &str) -> Option<String> {
    if value.is_empty() || value == "-" {
        None
    } else {
        Some(value.chars().map(big).collect())
    }
}

fn substitute(text: &str, table: &HashMap<char, char>) -> String {
    text.chars()
        .map(|value| big(table.get(&value).copied().unwrap_or(value)))
        .collect()
}

fn big(value: char) -> char {
    match value {
        'っ' => 'つ',
        'ゃ' => 'や',
        'ゅ' => 'ゆ',
        'ょ' => 'よ',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::{big, optional, substitute};
    use std::collections::HashMap;

    #[test]
    fn chars_become_old_forms() {
        let mut table = HashMap::new();
        table.insert('弁', '辯');
        assert_eq!(substitute("弁解", &table), "辯解");
        assert_eq!(substitute("花弁", &table), "花辯");
    }

    #[test]
    fn small_kana_become_large() {
        assert_eq!(big('っ'), 'つ');
        assert_eq!(big('ゃ'), 'や');
        assert_eq!(big('あ'), 'あ');
    }

    #[test]
    fn empty_and_dash_are_not_forms() {
        assert_eq!(optional("-"), None);
        assert_eq!(optional(""), None);
        assert_eq!(optional("花"), Some("花".to_string()));
        assert_eq!(optional("花瓣"), Some("花瓣".to_string()));
        assert_eq!(optional("きゃう"), Some("きやう".to_string()));
    }
}
