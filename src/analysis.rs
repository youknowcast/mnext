use crate::convert::{
    best_path_after, best_path_with_cost, word_modern, word_surface, Joint, Preference, Scorer,
    Segment, Tails, Word,
};
use crate::lexicon::Lexicon;
use crate::number;
use crate::profile::Profile;
use crate::romaji::Reading;
use crate::symbols;
use crate::unknown;

const OTHER_READING_LIMIT: u32 = 3_000;
const JOINT_LIMIT: usize = 8;

pub struct Analysis {
    pub reading: String,
    pub segments: Vec<Segment>,
    pub candidates: Vec<Vec<Word>>,
    pub choices: Vec<usize>,
    pub current: usize,
    pub cost: u32,
    state: Reading,
    origins: Vec<Vec<Origin>>,
}

#[derive(Clone)]
struct Origin {
    reading: String,
    segment: Segment,
    vowels: Vec<bool>,
}

pub fn analyze(
    lexicon: &Lexicon,
    reading: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Analysis> {
    analyze_reading(lexicon, Reading::kana(reading), scorer, preference)
}

pub fn analyze_input(
    lexicon: &Lexicon,
    input: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Analysis> {
    let reading = resolve(lexicon, input, scorer, preference);
    analyze_reading(lexicon, reading, scorer, preference)
}

fn analyze_reading(
    lexicon: &Lexicon,
    state: Reading,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Analysis> {
    let learned = Learned::new(&state, preference);
    let (segments, cost) = best_path_with_cost(lexicon, &state.text, scorer, &learned)?;
    let mut analysis = Analysis {
        reading: state.text.clone(),
        segments,
        candidates: Vec::new(),
        choices: Vec::new(),
        current: 0,
        cost,
        state,
        origins: Vec::new(),
    };
    analysis.fill(lexicon, scorer, preference);
    Some(analysis)
}

pub fn resolve(
    lexicon: &Lexicon,
    input: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Reading {
    let cost = |reading: &Reading| {
        let learned = Learned::new(reading, preference);
        best_path_with_cost(lexicon, &reading.text, scorer, &learned)
            .map_or(u32::MAX, |(_, cost)| cost)
    };
    let mut reading = Reading::new(input, Vec::new());
    let mut lowest = cost(&reading);
    for site in 0..reading.tails.len() {
        let other = reading.flipped(site);
        let value = cost(&other);
        if value < lowest {
            (reading, lowest) = (other, value);
        }
    }
    reading
}

fn joint(before: &str, after: &str) -> String {
    format!("{before}|{after}")
}

struct Learned<'a> {
    preference: &'a dyn Preference,
    tails: &'a [usize],
    joints: Vec<Joint>,
}

impl<'a> Learned<'a> {
    fn new(reading: &'a Reading, preference: &'a dyn Preference) -> Self {
        let mut joints = Vec::new();
        for &tail in &reading.tails {
            let (before, after) = reading.text.split_at(tail);
            for (begin, _) in before.char_indices().rev().take(JOINT_LIMIT) {
                for (at, value) in after.char_indices().take(JOINT_LIMIT) {
                    let next = at + value.len_utf8();
                    let bonus = preference.bonus(&joint(&before[begin..], &after[..next]), "");
                    if bonus > 0 {
                        let end = tail + next;
                        joints.push(Joint {
                            begin,
                            tail,
                            end,
                            bonus,
                        });
                    }
                }
            }
        }
        Learned {
            preference,
            tails: &reading.tails,
            joints,
        }
    }
}

impl Preference for Learned<'_> {
    fn bonus(&self, _reading: &str, _modern: &str) -> u32 {
        0
    }

    fn bonus_at(&self, reading: &str, begin: usize, end: usize, modern: &str) -> u32 {
        if self.tails.iter().any(|&tail| begin < tail && tail < end) {
            self.preference.bonus(&reading[begin..end], modern)
        } else {
            0
        }
    }

    fn joints(&self) -> &[Joint] {
        &self.joints
    }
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
    let (known, plain) = ordered_candidates(lexicon, reading, &[segment], 0, scorer, preference);
    let list: Vec<Word> = known
        .into_iter()
        .map(|(_, word)| word)
        .chain(plain)
        .collect();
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
    let origin = Origin {
        reading: reading.to_string(),
        segment,
        vowels: Vec::new(),
    };
    Some(Analysis {
        reading: reading.to_string(),
        segments: vec![segment],
        origins: vec![vec![origin; list.len()]],
        candidates: vec![list],
        choices: vec![0],
        current: 0,
        cost,
        state: Reading::kana(reading),
    })
}

fn ordered_candidates(
    lexicon: &Lexicon,
    reading: &str,
    segments: &[Segment],
    position: usize,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> (Vec<(u32, Word)>, Vec<Word>) {
    let Some(segment) = segments.get(position) else {
        return (Vec::new(), Vec::new());
    };
    let span = &reading[segment.begin..segment.end];
    let previous = position.checked_sub(1).map(|index| segments[index]);
    let next = segments.get(position + 1).copied();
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

    let known: Vec<(u32, Word)> = scored
        .into_iter()
        .map(|(cost, index)| (cost, Word::known(index)))
        .collect();
    let mut seen: Vec<String> = known
        .iter()
        .map(|(_, word)| word_modern(lexicon, *word, span))
        .collect();
    let mut result: Vec<Word> = Vec::new();
    let has_dictionary = !known.is_empty();
    let mut add_kana = |word: Word| {
        let modern = word_modern(lexicon, word, span);
        if !seen.contains(&modern) {
            seen.push(modern);
            result.push(word);
        }
    };
    if span.chars().any(unknown::is_kana) {
        let kana = if has_dictionary {
            [Word::Hiragana, Word::Katakana]
        } else {
            [Word::Katakana, Word::Hiragana]
        };
        for word in kana {
            add_kana(word);
        }
    }

    let mut literals = literal_candidates(span, preference);
    literals.sort_by_key(|(_, cost)| *cost);
    for (word, _) in literals {
        result.push(word);
    }

    if known.is_empty() && result.is_empty() {
        result.push(Word::Katakana);
    }
    (known, result)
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

    pub fn joints(&self, count: usize) -> Vec<String> {
        self.segments[..count.min(self.segments.len())]
            .windows(2)
            .filter(|pair| self.state.tails.contains(&pair[1].begin))
            .map(|pair| {
                joint(
                    &self.reading[pair[0].begin..pair[0].end],
                    &self.reading[pair[1].begin..pair[1].end],
                )
            })
            .collect()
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
        let reading = &self.origins[segment][candidate].reading;
        Some(word_surface(lexicon, word, reading, profile))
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
            .zip(&self.origins[segment])
            .position(|(&word, origin)| {
                origin.reading == span && word_modern(lexicon, word, span) == target
            })
        else {
            return false;
        };
        self.choices[segment] = index;
        true
    }

    pub fn choose(
        &mut self,
        lexicon: &Lexicon,
        scorer: &dyn Scorer,
        preference: &dyn Preference,
        segment: usize,
        candidate: usize,
    ) {
        let Some(origin) = self
            .origins
            .get(segment)
            .and_then(|list| list.get(candidate))
            .cloned()
        else {
            return;
        };
        self.choices[segment] = candidate;
        if origin.reading == self.segment_reading(segment) {
            return;
        }
        let (end, old_end) = (origin.segment.end, self.segments[segment].end);
        let chosen = self.state.with(origin.vowels);
        let vowels = (0..chosen.tails.len())
            .map(|site| {
                let touched = chosen.tails[site] <= end || self.state.tails[site] <= old_end;
                if touched {
                    chosen.vowels[site]
                } else {
                    self.state.vowels[site]
                }
            })
            .collect();
        self.state = self.state.with(vowels);
        self.reading = self.state.text.clone();
        self.segments.truncate(segment);
        self.segments.push(origin.segment);
        self.candidates.truncate(segment + 1);
        self.origins.truncate(segment + 1);
        self.choices.truncate(segment + 1);
        let learned = Learned::new(&self.state, preference);
        let left = Some(origin.segment);
        if let Some((rest, _)) = best_path_after(lexicon, &self.reading, left, scorer, &learned) {
            self.segments.extend(rest);
        }
        self.fill(lexicon, scorer, preference);
    }

    pub fn cycle(
        &mut self,
        lexicon: &Lexicon,
        scorer: &dyn Scorer,
        preference: &dyn Preference,
        segment: usize,
    ) {
        let count = self.candidate_count(segment);
        if count > 0 {
            let candidate = (self.choices[segment] + 1) % count;
            self.choose(lexicon, scorer, preference, segment, candidate);
        }
    }

    fn fill(&mut self, lexicon: &Lexicon, scorer: &dyn Scorer, preference: &dyn Preference) {
        if self.candidates.len() >= self.segments.len() {
            return;
        }
        let tails = self.other_tails(lexicon, scorer);
        for position in self.candidates.len()..self.segments.len() {
            let (words, origins) = self.list(lexicon, scorer, preference, position, &tails, false);
            self.candidates.push(words);
            self.origins.push(origins);
            self.choices.push(0);
        }
    }

    fn other_tails(&self, lexicon: &Lexicon, scorer: &dyn Scorer) -> Vec<(Reading, Tails)> {
        (0..self.state.tails.len())
            .map(|site| {
                let other = self.state.flipped(site);
                let tails = Tails::new(lexicon, &other.text, scorer);
                (other, tails)
            })
            .collect()
    }

    fn list(
        &self,
        lexicon: &Lexicon,
        scorer: &dyn Scorer,
        preference: &dyn Preference,
        position: usize,
        others: &[(Reading, Tails)],
        exact: bool,
    ) -> (Vec<Word>, Vec<Origin>) {
        let segment = self.segments[position];
        let begin = segment.begin;
        let previous = position.checked_sub(1).map(|index| self.segments[index]);
        let (known, plain) = ordered_candidates(
            lexicon,
            &self.reading,
            &self.segments,
            position,
            scorer,
            preference,
        );
        let span = self.segment_reading(position);
        let own = Origin {
            reading: span.to_string(),
            segment,
            vowels: self.state.vowels.clone(),
        };
        let mut seen: Vec<String> = known
            .iter()
            .map(|(_, word)| *word)
            .chain(plain.iter().copied())
            .map(|word| word_modern(lexicon, word, span))
            .collect();

        let beyond = self.cost_after(lexicon, scorer, position);
        let next = self.segments.get(position + 1).copied();
        let joint = |candidate: Segment| {
            let right = next.map_or_else(
                || scorer.finish(Some(candidate)),
                |next| scorer.connect(Some(candidate), next),
            );
            scorer.connect(previous, candidate) + right + beyond
        };
        let limit = known
            .iter()
            .filter_map(|(_, word)| word.index())
            .map(|index| {
                let entry = lexicon.entry(index);
                let candidate = Segment {
                    word: Word::known(index),
                    lid: entry.lid,
                    rid: entry.rid,
                    ..segment
                };
                entry.cost + joint(candidate)
            })
            .min()
            .unwrap_or_else(|| {
                span.chars().count() as u32 * unknown::COST_PER_CHAR + joint(segment)
            })
            + OTHER_READING_LIMIT;

        let mut added: Vec<(u32, Word, Origin)> = Vec::new();
        let mut kana: Vec<Origin> = Vec::new();
        for ((other, tails), &tail) in others.iter().zip(&self.state.tails) {
            if begin > tail {
                continue;
            }
            let word = |(end, index): (usize, usize)| {
                let entry = lexicon.entry(index);
                let candidate = Segment {
                    word: Word::known(index),
                    begin,
                    end,
                    lid: entry.lid,
                    rid: entry.rid,
                };
                let around = scorer
                    .connect(previous, candidate)
                    .saturating_add(tails.after(candidate, scorer));
                if entry.cost.saturating_add(around) > limit
                    || (exact && end != segment.end)
                    || seen.iter().any(|modern| modern == entry.modern)
                {
                    return None;
                }
                let reading = &other.text[begin..end];
                let cost = entry
                    .cost
                    .saturating_sub(preference.bonus(reading, entry.modern))
                    + around;
                let origin = Origin {
                    reading: reading.to_string(),
                    segment: candidate,
                    vowels: other.vowels.clone(),
                };
                Some((cost, candidate.word, origin))
            };
            let matches = lexicon.matches(&other.text, begin);
            let mut found: Vec<_> = matches
                .iter()
                .filter(|(end, _)| *end > tail)
                .filter_map(|&pair| word(pair))
                .collect();
            if found.is_empty() {
                let ending = matches
                    .iter()
                    .filter(|(end, _)| *end == tail)
                    .filter_map(|&pair| word(pair));
                found.extend(ending.min_by_key(|(cost, ..)| *cost));
            }
            found.sort_by_key(|(cost, ..)| *cost);
            for (cost, word, origin) in found {
                let modern = word_modern(lexicon, word, &origin.reading);
                if !seen.contains(&modern) {
                    seen.push(modern);
                    if !kana.iter().any(|value| value.reading == origin.reading) {
                        kana.push(origin.clone());
                    }
                    added.push((cost, word, origin));
                }
            }
            if known.is_empty() && tail < segment.end && !exact {
                let end = segment.end + other.text.len() - self.reading.len();
                kana.push(Origin {
                    reading: other.text[begin..end].to_string(),
                    segment: Segment { end, ..segment },
                    vowels: other.vowels.clone(),
                });
            }
        }

        let mut merged: Vec<(u32, Word, Origin)> = known
            .into_iter()
            .map(|(cost, word)| (cost + beyond, word, own.clone()))
            .collect();
        let mut plain = plain.into_iter().map(|word| (0, word, own.clone()));
        if merged.is_empty() {
            merged.extend(plain.next());
        }
        merged.extend(added);
        merged[1..].sort_by_key(|(cost, ..)| *cost);
        merged.extend(plain);
        for origin in kana {
            for word in [Word::Hiragana, Word::Katakana] {
                let modern = word_modern(lexicon, word, &origin.reading);
                if !seen.contains(&modern) {
                    seen.push(modern);
                    merged.push((0, word, origin.clone()));
                }
            }
        }
        merged
            .into_iter()
            .map(|(_, word, origin)| (word, origin))
            .unzip()
    }

    fn cost_after(&self, lexicon: &Lexicon, scorer: &dyn Scorer, position: usize) -> u32 {
        let rest = &self.segments[position + 1..];
        rest.iter()
            .enumerate()
            .map(|(index, &segment)| {
                let own = match segment.word {
                    Word::Known(index) => lexicon.entry(index).cost,
                    _ => {
                        let span = &self.reading[segment.begin..segment.end];
                        span.chars().count() as u32 * unknown::COST_PER_CHAR
                    }
                };
                own + match rest.get(index + 1) {
                    Some(&next) => scorer.connect(Some(segment), next),
                    None => scorer.finish(Some(segment)),
                }
            })
            .sum()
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
            self.origins.remove(position + 1);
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
        let (known, plain) = ordered_candidates(
            lexicon,
            &self.reading,
            &self.segments,
            position,
            scorer,
            preference,
        );
        if let Some(head) = known.iter().map(|(_, word)| *word).chain(plain).next() {
            let (lid, rid) = head.index().map_or(
                (unknown::GENERAL_NOUN_LID, unknown::GENERAL_NOUN_RID),
                |index| (lexicon.entry(index).lid, lexicon.entry(index).rid),
            );
            self.segments[position] = Segment {
                word: head,
                lid,
                rid,
                ..self.segments[position]
            };
        }
        let tails = self.other_tails(lexicon, scorer);
        let (list, origins) = self.list(lexicon, scorer, preference, position, &tails, true);
        self.origins[position] = origins;
        self.candidates[position] = list;
        self.choices[position] = 0;
    }
}
