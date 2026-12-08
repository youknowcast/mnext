use crate::convert::{best_path, word_surface, NoPreference, Preference, Scorer, Segment, Word};
use crate::lexicon::Lexicon;
use crate::profile::Profile;

pub struct Analysis {
    pub reading: String,
    pub segments: Vec<Segment>,
    pub candidates: Vec<Vec<Word>>,
    pub choices: Vec<usize>,
    pub current: usize,
}

pub fn analyze(
    lexicon: &Lexicon,
    reading: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Analysis> {
    let path = best_path(lexicon, reading, scorer, &NoPreference)?;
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
    if segment.word == Word::UNKNOWN {
        return vec![Word::UNKNOWN];
    }
    let span = &reading[segment.begin..segment.end];
    let previous = position.checked_sub(1).map(|index| segments[index]);
    let next = segments.get(position + 1).copied();
    let mut list: Vec<Word> = lexicon
        .candidates(reading, segment.begin, segment.end)
        .into_iter()
        .map(Word::known)
        .collect();
    list.sort_by_key(|word| {
        let Some(index) = word.index() else {
            return (u32::MAX, usize::MAX);
        };
        let entry = lexicon.entry(index);
        let candidate = Segment {
            word: *word,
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
        (cost, index)
    });
    list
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
        if boundary <= begin || boundary >= next_end {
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
