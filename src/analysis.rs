use crate::convert::{best_path, NoPreference, Preference, Scorer, Segment};
use crate::lexicon::Lexicon;
use crate::profile::Profile;

pub struct Analysis {
    pub reading: String,
    pub segments: Vec<Segment>,
    pub candidates: Vec<Vec<usize>>,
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
    let mut candidates = Vec::new();
    for (position, segment) in path.iter().enumerate() {
        let span = &reading[segment.begin..segment.end];
        let previous = position.checked_sub(1).map(|index| path[index]);
        let next = path.get(position + 1).copied();
        let mut list = lexicon.candidates(reading, segment.begin, segment.end);
        list.sort_by_key(|index| {
            let entry = lexicon.entry(*index);
            let candidate = Segment {
                entry: *index,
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
            (cost, *index)
        });
        candidates.push(list);
    }
    let choices = vec![0; candidates.len()];
    Some(Analysis {
        reading: reading.to_string(),
        segments: path,
        candidates,
        choices,
        current: 0,
    })
}

impl Analysis {
    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    pub fn candidate_count(&self, segment: usize) -> usize {
        self.candidates.get(segment).map(Vec::len).unwrap_or(0)
    }

    pub fn entry(&self, segment: usize) -> Option<usize> {
        let list = self.candidates.get(segment)?;
        let choice = *self.choices.get(segment)?;
        list.get(choice).copied()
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

    pub fn surface<'a>(&self, lexicon: &'a Lexicon, segment: usize, profile: Profile) -> &'a str {
        match self.entry(segment) {
            Some(index) => lexicon.surface(index, profile),
            None => "",
        }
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
}
