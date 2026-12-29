use crate::markedness::Projection;
use crate::orthography::Orthography;
use crate::profile::Profile;
use crate::symbols;
use crate::unknown;
use crate::words::{self, UserWord};
use std::borrow::Cow;
use std::cmp::Ordering;
use std::fs;
use std::io;
use std::path::Path;

const HEADER_SIZE: usize = 28;
const ENTRY_SIZE: usize = 32;
const INDEX_SIZE: usize = 16;

pub struct Entry<'a> {
    pub modern: &'a str,
    pub kyu: Option<&'a str>,
    pub maruya: Option<&'a str>,
    pub lid: u16,
    pub rid: u16,
    pub cost: u32,
}

pub struct Lexicon {
    bytes: Vec<u8>,
    entry_count: usize,
    index_count: usize,
    entry_at: usize,
    index_at: usize,
    string_at: usize,
    user: Vec<UserWord>,
    learned: Vec<(UserWord, u32)>,
    projection: Projection,
    orthography: Orthography,
}

impl Lexicon {
    pub fn load(path: &Path) -> io::Result<Self> {
        let directory = path.parent().unwrap_or_else(|| Path::new("."));
        let projection = Projection::load(directory);
        Self::load_inner(path, projection, true)
    }

    pub fn load_with(path: &Path, projection: Projection) -> io::Result<Self> {
        Self::load_inner(path, projection, true)
    }

    pub fn load_without_user_words(path: &Path, projection: Projection) -> io::Result<Self> {
        Self::load_inner(path, projection, false)
    }

    fn load_inner(path: &Path, projection: Projection, user_words: bool) -> io::Result<Self> {
        let bytes = fs::read(path)?;
        if bytes.len() < HEADER_SIZE {
            return Err(invalid("ヘッダが短い"));
        }
        if &bytes[0..4] != b"MNXF" {
            return Err(invalid("magic が違う"));
        }
        if read_u32(&bytes, 4) != 1 {
            return Err(invalid("version が違う"));
        }
        let entry_count = read_u32(&bytes, 8) as usize;
        let index_count = read_u32(&bytes, 12) as usize;
        let entry_at = read_u32(&bytes, 16) as usize;
        let index_at = read_u32(&bytes, 20) as usize;
        let string_at = read_u32(&bytes, 24) as usize;
        if string_at > bytes.len() {
            return Err(invalid("文字列の位置が範囲外"));
        }
        std::str::from_utf8(&bytes[string_at..]).map_err(|_| invalid("文字列が UTF-8 でない"))?;
        let directory = path.parent().unwrap_or_else(|| Path::new("."));
        let user = if user_words {
            words::load(&path.with_file_name("words.tsv"))
        } else {
            Vec::new()
        };
        Ok(Lexicon {
            bytes,
            entry_count,
            index_count,
            entry_at,
            index_at,
            string_at,
            user,
            learned: Vec::new(),
            projection,
            orthography: Orthography::load(directory),
        })
    }

    fn u32(&self, at: usize) -> u32 {
        read_u32(&self.bytes, at)
    }

    fn u16(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.bytes[at], self.bytes[at + 1]])
    }

    fn text(&self, offset: u32, length: u16) -> &str {
        let begin = self.string_at + offset as usize;
        let end = begin + length as usize;
        std::str::from_utf8(&self.bytes[begin..end]).expect("forms.bin の文字列が壊れている")
    }

    fn optional(&self, offset: u32, length: u16) -> Option<&str> {
        if length == 0 {
            None
        } else {
            Some(self.text(offset, length))
        }
    }

    fn index(&self, position: usize) -> (&str, usize, usize) {
        let at = self.index_at + position * INDEX_SIZE;
        (
            self.text(self.u32(at), self.u16(at + 4)),
            self.u32(at + 8) as usize,
            self.u32(at + 12) as usize,
        )
    }

    fn find(&self, reading: &str) -> Option<(usize, usize)> {
        let mut low = 0;
        let mut high = self.index_count;
        while low < high {
            let middle = (low + high) / 2;
            let (value, first, count) = self.index(middle);
            match value.cmp(reading) {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return Some((first, count)),
            }
        }
        None
    }

    fn lower_bound(&self, prefix: &str) -> usize {
        let mut low = 0;
        let mut high = self.index_count;
        while low < high {
            let middle = (low + high) / 2;
            let (value, _, _) = self.index(middle);
            if value < prefix {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    fn prefix_range(&self, prefix: &str) -> (usize, usize) {
        let start = self.lower_bound(prefix);
        let mut end = start;
        while end < self.index_count {
            let (value, _, _) = self.index(end);
            if !value.starts_with(prefix) {
                break;
            }
            end += 1;
        }
        (start, end)
    }

    pub fn for_each_prefix_entry<'a>(
        &'a self,
        prefix: &str,
        mut visit: impl FnMut(&'a str, usize),
    ) {
        if prefix.is_empty() {
            return;
        }
        let (start, end) = self.prefix_range(prefix);
        for position in start..end {
            let (reading, first, count) = self.index(position);
            for index in first..first + count {
                visit(reading, index);
            }
        }
        for (position, word) in self.user.iter().enumerate() {
            if word.reading.starts_with(prefix) {
                visit(&word.reading, self.entry_count + position);
            }
        }
        let learned_at = self.entry_count + self.user.len();
        for (position, (word, _)) in self.learned.iter().enumerate() {
            if word.reading.starts_with(prefix) {
                visit(&word.reading, learned_at + position);
            }
        }
    }

    pub fn matches(&self, reading: &str, begin: usize) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        let mut end = begin + 1;
        while end <= reading.len() {
            if reading.is_char_boundary(end) {
                let span = &reading[begin..end];
                if !symbols::is_literal(span) {
                    if let Some((first, count)) = self.find(span) {
                        for index in first..first + count {
                            found.push((end, index));
                        }
                    }
                    for (position, word) in self.user.iter().enumerate() {
                        if word.reading.as_str() == span {
                            found.push((end, self.entry_count + position));
                        }
                    }
                    let learned_at = self.entry_count + self.user.len();
                    for (position, (word, _)) in self.learned.iter().enumerate() {
                        if word.reading.as_str() == span {
                            found.push((end, learned_at + position));
                        }
                    }
                }
            }
            end += 1;
        }
        found
    }

    pub fn candidates(&self, reading: &str, begin: usize, end: usize) -> Vec<usize> {
        let mut found: Vec<usize> = self
            .matches(reading, begin)
            .into_iter()
            .filter(|(position, _)| *position == end)
            .map(|(_, index)| index)
            .collect();
        found.sort_by_key(|index| (self.entry(*index).cost, *index));
        found
    }

    pub fn entry(&self, index: usize) -> Entry<'_> {
        if index >= self.entry_count {
            let added = index - self.entry_count;
            let (word, cost) = match self.user.get(added) {
                Some(word) => (word, words::COST),
                None => {
                    let (word, cost) = &self.learned[added - self.user.len()];
                    (word, *cost)
                }
            };
            return Entry {
                modern: &word.modern,
                kyu: form(&word.kyu, &word.modern),
                maruya: form(&word.maruya, &word.modern),
                lid: words::LID,
                rid: words::RID,
                cost,
            };
        }
        let at = self.entry_at + index * ENTRY_SIZE;
        Entry {
            modern: self.text(self.u32(at), self.u16(at + 4)),
            kyu: self.optional(self.u32(at + 8), self.u16(at + 12)),
            maruya: self.optional(self.u32(at + 16), self.u16(at + 20)),
            lid: self.u16(at + 24),
            rid: self.u16(at + 26),
            cost: self.u32(at + 28),
        }
    }

    pub fn has_word(&self, reading: &str, modern: &str) -> bool {
        if let Some((first, count)) = self.find(reading) {
            for index in first..first + count {
                if self.entry(index).modern == modern {
                    return true;
                }
            }
        }
        self.user
            .iter()
            .any(|word| word.reading == reading && word.modern == modern)
    }

    pub fn order(&self, index: usize) -> (usize, &str) {
        let learned_at = self.entry_count + self.user.len();
        match index
            .checked_sub(learned_at)
            .and_then(|position| self.learned.get(position))
        {
            Some((word, _)) => (learned_at, word.modern.as_str()),
            None => (index, ""),
        }
    }

    pub fn add_learned(&mut self, reading: &str, modern: &str, count: u32) {
        let cost = words::learned_cost(reading, count);
        if let Some((_, known)) = self
            .learned
            .iter_mut()
            .find(|(word, _)| word.reading == reading && word.modern == modern)
        {
            *known = cost;
            return;
        }
        let (kyu, maruya) = self.orthography.derive(reading, modern);
        let word = UserWord {
            reading: reading.to_string(),
            modern: modern.to_string(),
            kyu,
            maruya,
        };
        self.learned.push((word, cost));
    }

    pub fn hiragana_surface(&self, reading: &str, profile: Profile) -> String {
        let modern = unknown::hiragana(reading);
        match profile {
            Profile::Gendai => modern,
            Profile::Kyu => self.orthography.derive(reading, &modern).0,
            Profile::Maruya => self.orthography.derive(reading, &modern).1,
        }
    }

    pub fn raw_surface(&self, index: usize, profile: Profile) -> &str {
        let entry = self.entry(index);
        match profile {
            Profile::Gendai => entry.modern,
            Profile::Kyu => entry.kyu.unwrap_or(entry.modern),
            Profile::Maruya => entry.maruya.unwrap_or(entry.modern),
        }
    }

    pub fn surface(&self, index: usize, profile: Profile) -> Cow<'_, str> {
        let entry = self.entry(index);
        let modern = entry.modern;
        let kyu = entry.kyu.unwrap_or(modern);
        let maruya = entry.maruya.unwrap_or(modern);
        let user_word = index >= self.entry_count;
        self.projection
            .surface(modern, kyu, maruya, profile, user_word)
    }
}

fn form<'a>(value: &'a str, modern: &str) -> Option<&'a str> {
    if value == modern {
        None
    } else {
        Some(value)
    }
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

#[cfg(test)]
mod tests {
    use super::Lexicon;
    use crate::config::MarkednessPolicy;
    use crate::markedness::{Level, Projection};
    use crate::profile::Profile;
    use std::path::{Path, PathBuf};

    fn temp_dir(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("mnext-lexicon-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("temp dir");
        directory
    }

    fn write_forms(path: &Path) {
        let modern = "気分";
        let kyu = "氣分";
        let reading = "きぶん";
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"MNXF");
        for value in [1u32, 1, 1, 28, 60, 76] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let maruya = "";
        for &(offset, length) in &[
            (0u32, modern.len() as u16),
            (modern.len() as u32, kyu.len() as u16),
            (0u32, maruya.len() as u16),
        ] {
            bytes.extend_from_slice(&offset.to_le_bytes());
            bytes.extend_from_slice(&length.to_le_bytes());
            bytes.extend_from_slice(&0u16.to_le_bytes());
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&100u32.to_le_bytes());
        for value in [12u32, reading.len() as u16 as u32, 0, 1] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(modern.as_bytes());
        bytes.extend_from_slice(kyu.as_bytes());
        bytes.extend_from_slice(reading.as_bytes());
        std::fs::write(path, bytes).expect("forms.bin");
    }

    fn avoid_high() -> Projection {
        let mut projection = Projection {
            kanji: None,
            markedness: MarkednessPolicy::AvoidHigh,
            ..Projection::default()
        };
        projection.chars.insert('気', '氣');
        projection.reverse.insert('氣', '気');
        projection.char_levels.insert('気', Level::High);
        projection
    }

    #[test]
    fn load_with_applies_the_given_projection() {
        let directory = temp_dir("load-with");
        let path = directory.join("forms.bin");
        write_forms(&path);
        let lexicon = Lexicon::load_with(&path, avoid_high()).expect("forms.bin");
        assert_eq!(lexicon.raw_surface(0, Profile::Kyu), "氣分");
        assert_eq!(lexicon.surface(0, Profile::Kyu), "気分");
        assert_eq!(lexicon.surface(0, Profile::Gendai), "気分");
    }

    #[test]
    fn load_reads_the_projection_from_the_forms_directory() {
        let directory = temp_dir("load");
        let path = directory.join("forms.bin");
        write_forms(&path);
        std::fs::write(directory.join("config.tsv"), "markedness\tavoidHigh\n")
            .expect("config.tsv");
        std::fs::write(
            directory.join("chars.tsv"),
            "# char\tkyu\tmaruya\n気\t氣\t-\n",
        )
        .expect("chars.tsv");
        std::fs::write(
            directory.join("markedness.tsv"),
            "# kind\tsurface\tlevel\tassociations\tstatus\tnote\nchar\t氣\thigh\t-\tprovisional\t-\n",
        )
        .expect("markedness.tsv");
        let lexicon = Lexicon::load(&path).expect("forms.bin");
        assert_eq!(lexicon.raw_surface(0, Profile::Kyu), "氣分");
        assert_eq!(lexicon.surface(0, Profile::Kyu), "気分");
    }
}
