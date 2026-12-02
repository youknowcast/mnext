use crate::profile::Profile;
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
    index_count: usize,
    entry_at: usize,
    index_at: usize,
    string_at: usize,
}

impl Lexicon {
    pub fn load(path: &Path) -> io::Result<Self> {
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
        let index_count = read_u32(&bytes, 12) as usize;
        let entry_at = read_u32(&bytes, 16) as usize;
        let index_at = read_u32(&bytes, 20) as usize;
        let string_at = read_u32(&bytes, 24) as usize;
        if string_at > bytes.len() {
            return Err(invalid("文字列の位置が範囲外"));
        }
        std::str::from_utf8(&bytes[string_at..]).map_err(|_| invalid("文字列が UTF-8 でない"))?;
        Ok(Lexicon {
            bytes,
            index_count,
            entry_at,
            index_at,
            string_at,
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

    pub fn matches(&self, reading: &str, begin: usize) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        let mut end = begin + 1;
        while end <= reading.len() {
            if reading.is_char_boundary(end) {
                if let Some((first, count)) = self.find(&reading[begin..end]) {
                    for index in first..first + count {
                        found.push((end, index));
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

    pub fn surface(&self, index: usize, profile: Profile) -> &str {
        let entry = self.entry(index);
        match profile {
            Profile::Gendai => entry.modern,
            Profile::Kyu => entry.kyu.unwrap_or(entry.modern),
            Profile::Maruya => entry.maruya.unwrap_or(entry.modern),
        }
    }
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}
