use std::io;
use std::path::Path;
use std::str::FromStr;

use crate::profile::Profile;
use crate::symbols::Punctuation;

pub const KEYS: [&str; 4] = ["ask.command", "punctuation", "profile", "spacing"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub ask_command: String,
    pub punctuation: Punctuation,
    pub profile: Profile,
    pub spacing: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ask_command: String::new(),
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
            "punctuation" => Some(self.punctuation.as_str().to_string()),
            "profile" => Some(self.profile.as_str().to_string()),
            "spacing" => Some(if self.spacing { "on" } else { "off" }.to_string()),
            _ => None,
        }
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        match key {
            "ask.command" => self.ask_command = value.to_string(),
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
    use super::{Config, KEYS};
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
        assert!(config.spacing);
    }

    #[test]
    fn save_and_load_round_trip() {
        let path = config_path("round-trip");
        let config = Config {
            ask_command: "llm --fast".to_string(),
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
