use std::io;
use std::path::Path;
use std::str::FromStr;

use crate::profile::Profile;
use crate::symbols::Punctuation;

pub const KEYS: [&str; 6] = [
    "ask.command",
    "kanji",
    "markedness",
    "punctuation",
    "profile",
    "spacing",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KanjiPreference {
    Modern,
    Balanced,
    Traditional,
}

impl KanjiPreference {
    pub fn as_str(self) -> &'static str {
        match self {
            KanjiPreference::Modern => "modern",
            KanjiPreference::Balanced => "balanced",
            KanjiPreference::Traditional => "traditional",
        }
    }
}

impl FromStr for KanjiPreference {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "modern" => Ok(KanjiPreference::Modern),
            "balanced" => Ok(KanjiPreference::Balanced),
            "traditional" => Ok(KanjiPreference::Traditional),
            other => Err(format!("知らない漢字の方針: {other}")),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkednessPolicy {
    #[default]
    Ignore,
    AvoidHigh,
    Avoid,
}

impl MarkednessPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            MarkednessPolicy::Ignore => "ignore",
            MarkednessPolicy::AvoidHigh => "avoidHigh",
            MarkednessPolicy::Avoid => "avoid",
        }
    }
}

impl FromStr for MarkednessPolicy {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "ignore" => Ok(MarkednessPolicy::Ignore),
            "avoidHigh" => Ok(MarkednessPolicy::AvoidHigh),
            "avoid" => Ok(MarkednessPolicy::Avoid),
            other => Err(format!("知らない有標性の方針: {other}")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub ask_command: String,
    pub kanji: Option<KanjiPreference>,
    pub markedness: MarkednessPolicy,
    pub punctuation: Punctuation,
    pub profile: Profile,
    pub spacing: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ask_command: String::new(),
            kanji: None,
            markedness: MarkednessPolicy::Ignore,
            punctuation: Punctuation::CommaPeriod,
            profile: Profile::Kyu,
            spacing: true,
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Config {
        let mut config = Config::default();
        let Ok(text) = std::fs::read_to_string(path) else {
            return config;
        };
        for line in text.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('\t') else {
                continue;
            };
            let _ = config.set(key, value);
        }
        config
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut text = String::new();
        for key in KEYS {
            let value = self.get(key).expect("known key");
            if value.is_empty() {
                continue;
            }
            text.push_str(key);
            text.push('\t');
            text.push_str(&value);
            text.push('\n');
        }
        std::fs::write(path, text)
    }

    pub fn get(&self, key: &str) -> Option<String> {
        match key {
            "ask.command" => Some(self.ask_command.clone()),
            "kanji" => Some(
                self.kanji
                    .map(KanjiPreference::as_str)
                    .unwrap_or_default()
                    .to_string(),
            ),
            "markedness" => Some(match self.markedness {
                MarkednessPolicy::Ignore => String::new(),
                other => other.as_str().to_string(),
            }),
            "punctuation" => Some(self.punctuation.as_str().to_string()),
            "profile" => Some(self.profile.as_str().to_string()),
            "spacing" => Some(if self.spacing { "on" } else { "off" }.to_string()),
            _ => None,
        }
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        match key {
            "ask.command" => self.ask_command = value.to_string(),
            "kanji" => {
                self.kanji = if value.is_empty() {
                    None
                } else {
                    Some(KanjiPreference::from_str(value)?)
                }
            }
            "markedness" => self.markedness = MarkednessPolicy::from_str(value)?,
            "punctuation" => self.punctuation = Punctuation::from_str(value)?,
            "profile" => self.profile = Profile::from_str(value)?,
            "spacing" => {
                self.spacing = match value {
                    "on" => true,
                    "off" => false,
                    other => return Err(format!("知らない値: {other}")),
                }
            }
            other => return Err(format!("知らないキー: {other}")),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, KanjiPreference, MarkednessPolicy, KEYS};
    use crate::profile::Profile;
    use crate::symbols::Punctuation;
    use std::path::PathBuf;

    fn config_path(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("mnext-config-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("temp dir");
        directory.join("config.tsv")
    }

    #[test]
    fn missing_file_keeps_the_defaults() {
        let path = config_path("missing").with_file_name("absent.tsv");
        let config = Config::load(&path);
        assert_eq!(config, Config::default());
        assert_eq!(config.punctuation, Punctuation::CommaPeriod);
        assert_eq!(config.profile, Profile::Kyu);
        assert_eq!(config.kanji, None);
        assert_eq!(config.markedness, MarkednessPolicy::Ignore);
        assert!(config.spacing);
    }

    #[test]
    fn save_and_load_round_trip() {
        let path = config_path("round-trip");
        let config = Config {
            ask_command: "llm --fast".to_string(),
            kanji: Some(KanjiPreference::Balanced),
            markedness: MarkednessPolicy::AvoidHigh,
            punctuation: Punctuation::Japanese,
            profile: Profile::Gendai,
            spacing: false,
        };
        config.save(&path).expect("save");
        assert_eq!(Config::load(&path), config);
    }

    #[test]
    fn set_rejects_unknown_keys_and_values() {
        let mut config = Config::default();
        assert!(config.set("ask.command", "llm --fast").is_ok());
        assert_eq!(config.get("ask.command").as_deref(), Some("llm --fast"));
        assert!(config.set("punctuation", "japanese").is_ok());
        assert!(config.set("profile", "gendai").is_ok());
        assert!(config.set("spacing", "off").is_ok());
        assert!(!config.spacing);
        assert!(config.set("spacing", "on").is_ok());
        assert!(config.spacing);
        assert!(config.set("unknown", "value").is_err());
        assert!(config.set("punctuation", "unknown").is_err());
        assert!(config.set("profile", "unknown").is_err());
        assert!(config.set("spacing", "unknown").is_err());
    }

    #[test]
    fn kanji_and_markedness_values_round_trip() {
        let mut config = Config::default();
        assert_eq!(config.get("kanji").as_deref(), Some(""));
        assert_eq!(config.get("markedness").as_deref(), Some(""));
        assert!(config.set("kanji", "balanced").is_ok());
        assert_eq!(config.get("kanji").as_deref(), Some("balanced"));
        assert!(config.set("markedness", "avoidHigh").is_ok());
        assert_eq!(config.get("markedness").as_deref(), Some("avoidHigh"));
        assert!(config.set("kanji", "").is_ok());
        assert_eq!(config.kanji, None);
        assert!(config.set("kanji", "unknown").is_err());
        assert!(config.set("markedness", "unknown").is_err());
    }

    #[test]
    fn list_reports_every_key() {
        let config = Config::default();
        for key in KEYS {
            assert!(config.get(key).is_some(), "{key}");
        }
    }

    #[test]
    fn c_api_reads_the_saved_settings() {
        let path = config_path("c-api");
        let config = Config {
            ask_command: String::new(),
            kanji: None,
            markedness: MarkednessPolicy::Ignore,
            punctuation: Punctuation::Japanese,
            profile: Profile::Maruya,
            spacing: false,
        };
        config.save(&path).expect("save");
        let path = std::ffi::CString::new(path.to_str().expect("path")).expect("cstring");
        assert_eq!(crate::capi::mnext_config_profile(path.as_ptr()), 2);
        assert_eq!(crate::capi::mnext_config_punctuation(path.as_ptr()), 1);
        assert_eq!(crate::capi::mnext_config_spacing(path.as_ptr()), 0);
    }
}
