use crate::convert::{
    best_path_with_cost, word_modern, word_surface, NoPreference, Preference, Scorer, Segment, Word,
};
use crate::lexicon::Lexicon;
use crate::number;
use crate::profile::Profile;
use crate::symbols;
use crate::unknown;

pub struct Analysis {
    pub reading: String,
    pub segments: Vec<Segment>,
    pub candidates: Vec<Vec<Word>>,
    pub choices: Vec<usize>,
    pub current: usize,
    pub cost: u32,
}

pub fn analyze(
    lexicon: &Lexicon,
    reading: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Analysis> {
    let (path, cost) = best_path_with_cost(lexicon, reading, scorer, &NoPreference)?;
    let candidates = (0..path.len())
        .map(|position| ordered_candidates(lexicon, reading, &path, position, scorer, preference))
        .collect();
    let choices = vec![0; path.len()];
    Some(Analysis {
        reading: reading.to_string(),
        segments: path,
        candidates,
        choices,
        current: 0,
        cost,
    })
}

pub fn analyze_input(
    lexicon: &Lexicon,
    input: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Analysis> {
    let mut best: Option<Analysis> = None;
    for reading in crate::romaji::to_kana_variants(input) {
        if let Some(analysis) = analyze(lexicon, &reading, scorer, preference) {
            if best
                .as_ref()
                .is_none_or(|current| analysis.cost < current.cost)
            {
                best = Some(analysis);
            }
        }
    }
    best
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KanaStyle {
    Hiragana,
    Katakana,
}

pub fn analyze_single(
    lexicon: &Lexicon,
    reading: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Analysis> {
    if reading.is_empty() {
        return None;
    }
    let mut segment = Segment {
        word: Word::Katakana,
        begin: 0,
        end: reading.len(),
        lid: unknown::GENERAL_NOUN_LID,
        rid: unknown::GENERAL_NOUN_RID,
    };
    let list = ordered_candidates(lexicon, reading, &[segment], 0, scorer, preference);
    let head = *list.first()?;
    segment.word = head;
    if let Some(index) = head.index() {
        let entry = lexicon.entry(index);
        segment.lid = entry.lid;
        segment.rid = entry.rid;
    }
    let cost = head
        .index()
        .map(|index| lexicon.entry(index).cost)
        .unwrap_or(0);
    Some(Analysis {
        reading: reading.to_string(),
        segments: vec![segment],
        candidates: vec![list],
        choices: vec![0],
        current: 0,
        cost,
    })
}

fn ordered_candidates(
    lexicon: &Lexicon,
    reading: &str,
    segments: &[Segment],
    position: usize,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Vec<Word> {
    let Some(segment) = segments.get(position) else {
        return Vec::new();
    };
    let span = &reading[segment.begin..segment.end];
    let previous = position.checked_sub(1).map(|index| segments[index]);
    let next = segments.get(position + 1).copied();
    let legacy_unknown = segment.word == Word::UNKNOWN;
    let mut result: Vec<Word> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut add = |word: Word| {
        let modern = word_modern(lexicon, word, span);
        if !seen.contains(&modern) {
            seen.push(modern);
            result.push(word);
        }
    };

    if !legacy_unknown {
        let mut scored: Vec<(u32, usize)> = Vec::new();
        for index in lexicon.candidates(reading, segment.begin, segment.end) {
            let entry = lexicon.entry(index);
            let candidate = Segment {
                word: Word::known(index),
                begin: segment.begin,
                end: segment.end,
                lid: entry.lid,
                rid: entry.rid,
            };
            let mut cost = entry
                .cost
                .saturating_sub(preference.bonus(span, entry.modern));
            cost += scorer.connect(previous, candidate);
            match next {
                Some(following) => cost += scorer.connect(Some(candidate), following),
                None => cost += scorer.finish(Some(candidate)),
            }
            scored.push((cost, index));
        }
        scored.sort_by_key(|(cost, index)| (*cost, *index));
        let has_dictionary = !scored.is_empty();
        for (_, index) in scored {
            add(Word::known(index));
        }
        if span.chars().any(unknown::is_kana) {
            let kana = if has_dictionary {
                [Word::Hiragana, Word::Katakana]
            } else {
                [Word::Katakana, Word::Hiragana]
            };
            for word in kana {
                add(word);
            }
        }
    }

    let mut literals = literal_candidates(span, preference);
    literals.sort_by_key(|(_, cost)| *cost);
    for (word, _) in literals {
        add(word);
    }

    if result.is_empty() {
        result.push(Word::UNKNOWN);
    }
    result
}

const LITERAL_COST: u32 = 3_600;
const NAME_COST: u32 = 100_000;

fn literal_candidates(reading: &str, preference: &dyn Preference) -> Vec<(Word, u32)> {
    let mut found: Vec<(Word, u32)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    if !reading.is_empty() && reading.chars().all(|character| character.is_ascii_digit()) {
        for style in number::STYLES {
            let surface = number::surface(reading, style);
            if seen.iter().any(|value| value == &surface) {
                continue;
            }
            let cost = LITERAL_COST.saturating_sub(preference.bonus(reading, &surface));
            found.push((Word::Number(style), cost));
            seen.push(surface);
        }
    } else if let Some((full, half)) = symbols::key(reading) {
        for surface in [full, half] {
            let cost = LITERAL_COST.saturating_sub(preference.bonus(reading, surface));
            found.push((Word::Symbol(surface), cost));
        }
    } else if let Some(surfaces) = symbols::names(reading) {
        for surface in surfaces {
            let cost = NAME_COST.saturating_sub(preference.bonus(reading, surface));
            found.push((Word::Symbol(surface), cost));
        }
    }

    found
}

impl Analysis {
    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    pub fn candidate_count(&self, segment: usize) -> usize {
        self.candidates.get(segment).map(Vec::len).unwrap_or(0)
    }

    pub fn word(&self, segment: usize) -> Option<Word> {
        let list = self.candidates.get(segment)?;
        let choice = *self.choices.get(segment)?;
        list.get(choice).copied()
    }

    pub fn entry(&self, segment: usize) -> Option<usize> {
        self.word(segment)?.index()
    }

    pub fn candidate_modern(&self, lexicon: &Lexicon, segment: usize) -> Option<String> {
        match self.word(segment)? {
            Word::Known(index) => Some(lexicon.entry(index).modern.to_string()),
            Word::Unknown => None,
            word => Some(word_surface(
                lexicon,
                word,
                self.segment_reading(segment),
                Profile::Gendai,
            )),
        }
    }

    pub fn segment_reading(&self, segment: usize) -> &str {
        match self.segments.get(segment) {
            Some(position) => &self.reading[position.begin..position.end],
            None => "",
        }
    }

    pub fn remaining_reading(&self) -> &str {
        match self.segments.get(self.current) {
            Some(position) => &self.reading[position.end..],
            None => "",
        }
    }

    pub fn text_through_current(&self, lexicon: &Lexicon, profile: Profile) -> String {
        let end = self.current.saturating_add(1).min(self.segment_count());
        (0..end)
            .map(|segment| self.surface(lexicon, segment, profile))
            .collect()
    }

    pub fn surface(&self, lexicon: &Lexicon, segment: usize, profile: Profile) -> String {
        let candidate = self.choices.get(segment).copied().unwrap_or(0);
        if let Some(surface) = self.candidate_surface(lexicon, segment, candidate, profile) {
            return surface;
        }
        match self.segments.get(segment) {
            Some(span) => self.reading[span.begin..span.end].to_string(),
            None => String::new(),
        }
    }

    pub fn candidate_surface(
        &self,
        lexicon: &Lexicon,
        segment: usize,
        candidate: usize,
        profile: Profile,
    ) -> Option<String> {
        let word = *self.candidates.get(segment)?.get(candidate)?;
        let span = self.segments.get(segment)?;
        Some(word_surface(
            lexicon,
            word,
            &self.reading[span.begin..span.end],
            profile,
        ))
    }

    pub fn text(&self, lexicon: &Lexicon, profile: Profile) -> String {
        (0..self.segment_count())
            .map(|segment| self.surface(lexicon, segment, profile))
            .collect()
    }

    pub fn choose_kana(&mut self, lexicon: &Lexicon, segment: usize, style: KanaStyle) -> bool {
        let Some(position) = self.segments.get(segment) else {
            return false;
        };
        let span = &self.reading[position.begin..position.end];
        let target = match style {
            KanaStyle::Hiragana => unknown::hiragana(span),
            KanaStyle::Katakana => unknown::surface(span),
        };
        let Some(list) = self.candidates.get(segment) else {
            return false;
        };
        let Some(index) = list
            .iter()
            .position(|&word| word_modern(lexicon, word, span) == target)
        else {
            return false;
        };
        self.choices[segment] = index;
        true
    }

    pub fn choose_all_kana(&mut self, lexicon: &Lexicon, style: KanaStyle) {
        for segment in 0..self.segment_count() {
            self.choose_kana(lexicon, segment, style);
        }
    }

    pub fn choose(&mut self, segment: usize, candidate: usize) {
        if let Some(list) = self.candidates.get(segment) {
            if candidate < list.len() {
                self.choices[segment] = candidate;
            }
        }
    }

    pub fn cycle(&mut self, segment: usize) {
        if let Some(list) = self.candidates.get(segment) {
            if !list.is_empty() {
                self.choices[segment] = (self.choices[segment] + 1) % list.len();
            }
        }
    }

    pub fn shift(&mut self, delta: isize) {
        let count = self.segment_count() as isize;
        if count == 0 {
            return;
        }
        self.current = (self.current as isize + delta).rem_euclid(count) as usize;
    }

    pub fn resize(
        &mut self,
        lexicon: &Lexicon,
        scorer: &dyn Scorer,
        preference: &dyn Preference,
        delta: isize,
    ) {
        if delta == 0 {
            return;
        }
        let step = delta.signum();
        for _ in 0..delta.abs() {
            if !self.resize_once(lexicon, scorer, preference, step) {
                break;
            }
        }
    }

    fn resize_once(
        &mut self,
        lexicon: &Lexicon,
        scorer: &dyn Scorer,
        preference: &dyn Preference,
        step: isize,
    ) -> bool {
        let position = self.current;
        let Some(next) = self.segments.get(position + 1) else {
            return false;
        };
        let begin = self.segments[position].begin;
        let end = self.segments[position].end;
        let next_end = next.end;
        let boundary = if step > 0 {
            match self.reading[end..].chars().next() {
                Some(value) => end + value.len_utf8(),
                None => return false,
            }
        } else {
            match self.reading[begin..end].chars().next_back() {
                Some(value) => end - value.len_utf8(),
                None => return false,
            }
        };
        if boundary <= begin {
            return false;
        }
        if step > 0 && boundary == next_end {
            self.segments[position].end = next_end;
            self.segments.remove(position + 1);
            self.candidates.remove(position + 1);
            self.choices.remove(position + 1);
            self.refresh(lexicon, scorer, preference, position);
            return true;
        }
        if boundary >= next_end {
            return false;
        }
        self.segments[position].end = boundary;
        self.segments[position + 1].begin = boundary;
        self.refresh(lexicon, scorer, preference, position);
        self.refresh(lexicon, scorer, preference, position + 1);
        true
    }

    fn refresh(
        &mut self,
        lexicon: &Lexicon,
        scorer: &dyn Scorer,
        preference: &dyn Preference,
        position: usize,
    ) {
        let list = ordered_candidates(
            lexicon,
            &self.reading,
            &self.segments,
            position,
            scorer,
            preference,
        );
        if let Some(head) = list.first().copied() {
            self.segments[position].word = head;
            match head.index() {
                Some(index) => {
                    let entry = lexicon.entry(index);
                    self.segments[position].lid = entry.lid;
                    self.segments[position].rid = entry.rid;
                }
                None => {
                    self.segments[position].lid = crate::unknown::GENERAL_NOUN_LID;
                    self.segments[position].rid = crate::unknown::GENERAL_NOUN_RID;
                }
            }
        }
        self.candidates[position] = list;
        self.choices[position] = 0;
    }
}
