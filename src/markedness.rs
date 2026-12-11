use crate::config::{Config, KanjiPreference, MarkednessPolicy};
use crate::profile::Profile;
use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Low,
    Medium,
    High,
}

impl Level {
    fn parse(value: &str) -> Option<Level> {
        match value {
            "low" => Some(Level::Low),
            "medium" => Some(Level::Medium),
            "high" => Some(Level::High),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Projection {
    pub kanji: Option<KanjiPreference>,
    pub markedness: MarkednessPolicy,
    pub chars: HashMap<char, char>,
    pub reverse: HashMap<char, char>,
    pub char_levels: HashMap<char, Level>,
    pub word_levels: HashMap<String, Level>,
}

impl Projection {
    pub fn load(directory: &Path) -> Projection {
        let config = Config::load(&directory.join("config.tsv"));
        let mut projection = Projection {
            kanji: config.kanji,
            markedness: config.markedness,
            ..Projection::default()
        };
        projection.read_chars(&directory.join("chars.tsv"));
        projection.read_markedness(&directory.join("markedness.tsv"));
        projection.read_markedness(&directory.join("local/markedness.tsv"));
        projection
    }

    pub fn surface<'a>(
        &self,
        modern: &'a str,
        kyu: &'a str,
        maruya: &'a str,
        profile: Profile,
        user_word: bool,
    ) -> Cow<'a, str> {
        if profile == Profile::Gendai {
            return Cow::Borrowed(modern);
        }
        if user_word {
            return Cow::Borrowed(raw(profile, modern, kyu, maruya));
        }
        let (base, promote) = match self.kanji {
            Some(KanjiPreference::Modern) => (maruya, false),
            Some(KanjiPreference::Traditional) => (kyu, false),
            Some(KanjiPreference::Balanced) => (maruya, true),
            None => (raw(profile, modern, kyu, maruya), false),
        };
        let threshold = match self.markedness {
            MarkednessPolicy::Ignore => None,
            MarkednessPolicy::AvoidHigh => Some(Level::High),
            MarkednessPolicy::Avoid => Some(Level::Medium),
        };
        if !promote && threshold.is_none() {
            return Cow::Borrowed(base);
        }
        let mut text = base.to_string();
        if promote {
            text = self.promote(modern, &text);
        }
        if let Some(threshold) = threshold {
            text = self.revert(modern, &text, threshold);
        }
        Cow::Owned(text)
    }

    fn level_of(&self, word: &str, modern: char) -> Option<Level> {
        let level = self.char_levels.get(&modern).copied()?;
        Some(self.word_levels.get(word).copied().unwrap_or(level))
    }

    fn promote(&self, word: &str, base: &str) -> String {
        base.chars()
            .map(|character| {
                if self.level_of(word, character) == Some(Level::Low) {
                    self.chars.get(&character).copied().unwrap_or(character)
                } else {
                    character
                }
            })
            .collect()
    }

    fn revert(&self, word: &str, base: &str, threshold: Level) -> String {
        base.chars()
            .map(|character| {
                let Some(modern) = self.reverse.get(&character).copied() else {
                    return character;
                };
                match self.level_of(word, modern) {
                    Some(level) if level >= threshold => modern,
                    _ => character,
                }
            })
            .collect()
    }

    fn read_chars(&mut self, path: &Path) {
        let Ok(text) = fs::read_to_string(path) else {
            return;
        };
        for line in text.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 2 {
                continue;
            }
            let Some(modern) = single(fields[0]) else {
                continue;
            };
            let Some(kyu) = single(fields[1]) else {
                continue;
            };
            if modern == kyu {
                continue;
            }
            self.chars.insert(modern, kyu);
            self.reverse.insert(kyu, modern);
        }
    }

    fn read_markedness(&mut self, path: &Path) {
        let Ok(text) = fs::read_to_string(path) else {
            return;
        };
        for line in text.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 3 {
                continue;
            }
            let Some(level) = Level::parse(fields[2]) else {
                continue;
            };
            match fields[0] {
                "char" => {
                    let Some(old) = single(fields[1]) else {
                        continue;
                    };
                    let Some(modern) = self.reverse.get(&old).copied() else {
                        continue;
                    };
                    self.char_levels.insert(modern, level);
                }
                "word" => {
                    self.word_levels.insert(fields[1].to_string(), level);
                }
                _ => {}
            }
        }
    }
}

fn raw<'a>(profile: Profile, modern: &'a str, kyu: &'a str, maruya: &'a str) -> &'a str {
    match profile {
        Profile::Gendai => modern,
        Profile::Kyu => kyu,
        Profile::Maruya => maruya,
    }
}

fn single(value: &str) -> Option<char> {
    let mut chars = value.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(first)
}

#[cfg(test)]
mod tests {
    use super::{Level, Projection};
    use crate::config::{KanjiPreference, MarkednessPolicy};
    use crate::profile::Profile;
    use std::path::PathBuf;

    fn projection(
        kanji: Option<KanjiPreference>,
        markedness: MarkednessPolicy,
        chars: &[(char, char)],
        char_levels: &[(char, Level)],
        word_levels: &[(&str, Level)],
    ) -> Projection {
        let mut projection = Projection {
            kanji,
            markedness,
            ..Projection::default()
        };
        for &(modern, kyu) in chars {
            projection.chars.insert(modern, kyu);
            projection.reverse.insert(kyu, modern);
        }
        for &(modern, level) in char_levels {
            projection.char_levels.insert(modern, level);
        }
        for &(word, level) in word_levels {
            projection.word_levels.insert(word.to_string(), level);
        }
        projection
    }

    fn temp_dir(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("mnext-markedness-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("temp dir");
        directory
    }

    #[test]
    fn the_default_projection_returns_the_raw_form() {
        let projection = Projection::default();
        assert_eq!(
            projection.surface("気分", "氣分", "気分", Profile::Kyu, false),
            "氣分"
        );
        assert_eq!(
            projection.surface("気分", "氣分", "気分", Profile::Maruya, false),
            "気分"
        );
        assert_eq!(
            projection.surface("気分", "氣分", "気分", Profile::Gendai, false),
            "気分"
        );
    }

    #[test]
    fn avoid_high_reverts_only_the_high_old_characters() {
        let projection = projection(
            None,
            MarkednessPolicy::AvoidHigh,
            &[('気', '氣'), ('歴', '歷')],
            &[('気', Level::High), ('歴', Level::Low)],
            &[],
        );
        assert_eq!(
            projection.surface("気分", "氣分", "気分", Profile::Kyu, false),
            "気分"
        );
        assert_eq!(
            projection.surface("歴史", "歷史", "歴史", Profile::Kyu, false),
            "歷史"
        );
    }

    #[test]
    fn avoid_reverts_the_medium_characters_as_well() {
        let chars = [('気', '氣')];
        let levels = [('気', Level::Medium)];
        let avoid = projection(None, MarkednessPolicy::Avoid, &chars, &levels, &[]);
        assert_eq!(
            avoid.surface("気分", "氣分", "気分", Profile::Kyu, false),
            "気分"
        );
        let avoid_high = projection(None, MarkednessPolicy::AvoidHigh, &chars, &levels, &[]);
        assert_eq!(
            avoid_high.surface("気分", "氣分", "気分", Profile::Kyu, false),
            "氣分"
        );
    }

    #[test]
    fn balanced_promotes_only_the_low_characters() {
        let projection = projection(
            Some(KanjiPreference::Balanced),
            MarkednessPolicy::Ignore,
            &[('気', '氣'), ('歴', '歷'), ('学', '學')],
            &[('気', Level::High), ('歴', Level::Low)],
            &[],
        );
        assert_eq!(
            projection.surface("気分", "氣分", "気分", Profile::Kyu, false),
            "気分"
        );
        assert_eq!(
            projection.surface("歴史", "歷史", "歴史", Profile::Kyu, false),
            "歷史"
        );
        assert_eq!(
            projection.surface("学問", "學問", "学問", Profile::Kyu, false),
            "学問"
        );
    }

    #[test]
    fn a_word_rule_overrides_the_character_rule() {
        let chars = [('気', '氣')];
        let levels = [('気', Level::High)];
        let words = [("気功", Level::Medium)];
        let avoid_high = projection(None, MarkednessPolicy::AvoidHigh, &chars, &levels, &words);
        assert_eq!(
            avoid_high.surface("気功", "氣功", "気功", Profile::Kyu, false),
            "氣功"
        );
        let avoid = projection(None, MarkednessPolicy::Avoid, &chars, &levels, &words);
        assert_eq!(
            avoid.surface("気功", "氣功", "気功", Profile::Kyu, false),
            "気功"
        );
    }

    #[test]
    fn user_words_bypass_the_projection() {
        let avoid_high = projection(
            None,
            MarkednessPolicy::AvoidHigh,
            &[('気', '氣')],
            &[('気', Level::High)],
            &[],
        );
        assert_eq!(
            avoid_high.surface("気分", "氣分", "気分", Profile::Kyu, true),
            "氣分"
        );
        let traditional = projection(
            Some(KanjiPreference::Traditional),
            MarkednessPolicy::Ignore,
            &[('気', '氣')],
            &[],
            &[],
        );
        assert_eq!(
            traditional.surface("気分", "氣分", "気分", Profile::Kyu, true),
            "氣分"
        );
    }

    #[test]
    fn gendai_ignores_the_kanji_setting() {
        let projection = projection(
            Some(KanjiPreference::Traditional),
            MarkednessPolicy::Avoid,
            &[('気', '氣')],
            &[('気', Level::High)],
            &[],
        );
        assert_eq!(
            projection.surface("気分", "氣分", "気分", Profile::Gendai, false),
            "気分"
        );
    }

    #[test]
    fn the_kanji_setting_replaces_the_profile_base() {
        let modern = projection(
            Some(KanjiPreference::Modern),
            MarkednessPolicy::Ignore,
            &[('気', '氣')],
            &[],
            &[],
        );
        assert_eq!(
            modern.surface("気分", "氣分", "気分", Profile::Kyu, false),
            "気分"
        );
        let traditional = projection(
            Some(KanjiPreference::Traditional),
            MarkednessPolicy::Ignore,
            &[('気', '氣')],
            &[],
            &[],
        );
        assert_eq!(
            traditional.surface("気分", "氣分", "気分", Profile::Maruya, false),
            "氣分"
        );
    }

    #[test]
    fn load_reads_the_config_and_the_local_override() {
        let directory = temp_dir("load");
        std::fs::write(directory.join("config.tsv"), "markedness\tavoidHigh\n").expect("config");
        std::fs::write(
            directory.join("chars.tsv"),
            "# char\tkyu\tmaruya\n気\t氣\t-\n",
        )
        .expect("chars");
        std::fs::write(
            directory.join("markedness.tsv"),
            "# kind\tsurface\tlevel\tassociations\tstatus\tnote\nchar\t氣\tlow\t-\tprovisional\t-\n",
        )
        .expect("markedness");
        std::fs::create_dir_all(directory.join("local")).expect("local");
        std::fs::write(
            directory.join("local/markedness.tsv"),
            "# kind\tsurface\tlevel\tassociations\tstatus\tnote\nchar\t氣\thigh\t-\tprovisional\t-\n",
        )
        .expect("local markedness");
        let projection = Projection::load(&directory);
        assert_eq!(projection.kanji, None);
        assert_eq!(projection.markedness, MarkednessPolicy::AvoidHigh);
        assert_eq!(
            projection.surface("気分", "氣分", "気分", Profile::Kyu, false),
            "気分"
        );
    }
}
