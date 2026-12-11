use crate::profile::Profile;
use std::fs;
use std::path::{Path, PathBuf};

pub const FRESH_SECONDS: u64 = 600;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub reading: String,
    pub modern: String,
    pub kyu: String,
    pub maruya: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub time: u64,
    pub profile: Profile,
    pub eisu: bool,
    pub buffer: String,
    pub reading: String,
    pub text: String,
    pub segments: Vec<Segment>,
}

impl State {
    pub fn parse(input: &str) -> Option<State> {
        let mut lines = input.lines();
        if lines.next()? != "# mnext state 1" {
            return None;
        }

        let mut time: Option<u64> = None;
        let mut profile: Option<Profile> = None;
        let mut reading: Option<String> = None;
        let mut eisu = false;
        let mut buffer = String::new();
        let mut text = String::new();
        let mut segments = Vec::new();

        for line in lines {
            let Some((key, value)) = line.split_once('\t') else {
                continue;
            };
            match key {
                "time" => time = value.parse().ok(),
                "profile" => profile = value.parse().ok(),
                "eisu" => eisu = value == "1",
                "buffer" => buffer = value.to_string(),
                "reading" => reading = Some(value.to_string()),
                "text" => text = value.to_string(),
                "segment" => {
                    let mut fields = value.split('\t');
                    let (Some(reading), Some(modern), Some(kyu), Some(maruya)) =
                        (fields.next(), fields.next(), fields.next(), fields.next())
                    else {
                        continue;
                    };
                    segments.push(Segment {
                        reading: reading.to_string(),
                        modern: modern.to_string(),
                        kyu: kyu.to_string(),
                        maruya: maruya.to_string(),
                    });
                }
                _ => {}
            }
        }

        Some(State {
            time: time?,
            profile: profile?,
            eisu,
            buffer,
            reading: reading?,
            text,
            segments,
        })
    }

    pub fn load(path: &Path) -> Option<State> {
        State::parse(&fs::read_to_string(path).ok()?)
    }

    pub fn is_fresh(&self, now: u64) -> bool {
        now.saturating_sub(self.time) <= FRESH_SECONDS
    }
}

pub fn path() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(PathBuf::from(runtime).join("mnext").join("state.tsv"))
}

#[cfg(test)]
mod tests {
    use super::{State, FRESH_SECONDS};

    const GOOD: &str = "\
# mnext state 1
time\t1000
profile\tkyu
eisu\t0
buffer\tyosasau
reading\tよささう
text\tよささう
segment\tよささう\tよささう\tよささう\tよささう
";

    #[test]
    fn a_normal_state_is_parsed() {
        let state = State::parse(GOOD).expect("state");
        assert_eq!(state.time, 1000);
        assert_eq!(state.profile.as_str(), "kyu");
        assert!(!state.eisu);
        assert_eq!(state.buffer, "yosasau");
        assert_eq!(state.reading, "よささう");
        assert_eq!(state.text, "よささう");
        assert_eq!(state.segments.len(), 1);
        assert_eq!(state.segments[0].reading, "よささう");
        assert_eq!(state.segments[0].modern, "よささう");
    }

    #[test]
    fn an_old_state_is_not_fresh() {
        let state = State::parse(GOOD).expect("state");
        assert!(state.is_fresh(state.time + FRESH_SECONDS));
        assert!(!state.is_fresh(state.time + FRESH_SECONDS + 1));
    }

    #[test]
    fn a_missing_required_field_is_rejected() {
        assert!(State::parse(&GOOD.replace("time\t1000\n", "")).is_none());
        assert!(State::parse(&GOOD.replace("profile\tkyu\n", "")).is_none());
        assert!(State::parse(&GOOD.replace("reading\tよささう\n", "")).is_none());
        assert!(State::parse("# other\n").is_none());
        assert!(State::parse("").is_none());
    }

    #[test]
    fn optional_fields_default_to_empty() {
        let text = "\
# mnext state 1
time\t1
profile\tgendai
reading\tかな
";
        let state = State::parse(text).expect("state");
        assert!(!state.eisu);
        assert!(state.buffer.is_empty());
        assert!(state.text.is_empty());
        assert!(state.segments.is_empty());
    }
}
