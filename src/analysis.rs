use crate::convert::{
    best_path, word_modern, word_surface, NoPreference, Preference, Scorer, Segment, Word,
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
    original_heads: Vec<Word>,
    contexts: Vec<Context>,
    whole: bool,
}

type Context = (Option<Segment>, Option<Segment>);

const WHOLE_LIMIT: usize = 12;

pub fn analyze(
    lexicon: &Lexicon,
    reading: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Analysis> {
    let path = best_path(lexicon, reading, scorer, &NoPreference)?;
    let mut candidates = Vec::with_capacity(path.len());
    let mut original_heads = Vec::with_capacity(path.len());
    let mut contexts = Vec::with_capacity(path.len());
    for position in 0..path.len() {
        let context = context_of(&path, position);
        let (list, head, _) = ordered_candidates(
            lexicon,
            reading,
            path[position],
            context,
            scorer,
            preference,
        );
        candidates.push(list);
        original_heads.push(head);
        contexts.push(context);
    }
    let choices = vec![0; path.len()];
    Some(Analysis {
        reading: reading.to_string(),
        segments: path,
        candidates,
        choices,
        current: 0,
        original_heads,
        contexts,
        whole: false,
    })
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
    let (list, original_head, _) =
        ordered_candidates(lexicon, reading, segment, (None, None), scorer, preference);
    let head = *list.first()?;
    segment.word = head;
    if let Some(index) = head.index() {
        let entry = lexicon.entry(index);
        segment.lid = entry.lid;
        segment.rid = entry.rid;
    }
    Some(Analysis {
        reading: reading.to_string(),
        segments: vec![segment],
        candidates: vec![list],
        choices: vec![0],
        current: 0,
        original_heads: vec![original_head],
        contexts: vec![(None, None)],
        whole: false,
    })
}

fn context_of(segments: &[Segment], position: usize) -> Context {
    (
        position.checked_sub(1).map(|index| segments[index]),
        segments.get(position + 1).copied(),
    )
}

fn ordered_candidates(
    lexicon: &Lexicon,
    reading: &str,
    segment: Segment,
    (previous, next): Context,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> (Vec<Word>, Word, Vec<Option<u32>>) {
    let span = &reading[segment.begin..segment.end];
    let mut scored: Vec<(u32, usize)> = Vec::new();
    let mut original: Option<(u32, usize)> = None;
    let mut raws: Vec<(usize, u32)> = Vec::new();
    for index in lexicon.candidates(reading, segment.begin, segment.end) {
        let entry = lexicon.entry(index);
        let candidate = Segment {
            word: Word::known(index),
            begin: segment.begin,
            end: segment.end,
            lid: entry.lid,
            rid: entry.rid,
        };
        let link = scorer.connect(previous, candidate)
            + match next {
                Some(following) => scorer.connect(Some(candidate), following),
                None => scorer.finish(Some(candidate)),
            };
        let mut cost = entry
            .cost
            .saturating_sub(preference.bonus(span, entry.modern));
        cost += link;
        scored.push((cost, index));
        let raw = (entry.cost + link, index);
        raws.push((index, entry.cost + link));
        if original
            .is_none_or(|best| (raw.0, lexicon.order(raw.1)) < (best.0, lexicon.order(best.1)))
        {
            original = Some(raw);
        }
    }
    scored.sort_by_key(|(cost, index)| (*cost, lexicon.order(*index)));

    let mut result: Vec<Word> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (_, index) in scored {
        let word = Word::known(index);
        seen.push(word_modern(lexicon, word, span));
        result.push(word);
    }
    let has_dictionary = !result.is_empty();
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

    if result.is_empty() {
        result.push(Word::Katakana);
    }
    let original_head = match original {
        Some((_, index)) => Word::known(index),
        None if span.chars().any(unknown::is_kana) => Word::Katakana,
        None => {
            let mut literals = literal_candidates(span, &NoPreference);
            literals.sort_by_key(|(_, cost)| *cost);
            literals.first().map_or(Word::Katakana, |(word, _)| *word)
        }
    };
    if preference.has_corrections() {
        let head = word_modern(lexicon, original_head, span);
        if let Some((target, limit)) = preference.correction(span, &head) {
            let gap = result
                .iter()
                .filter(|&&word| word_modern(lexicon, word, span) == target)
                .filter_map(|&word| gap_of(&raws, original, word))
                .min();
            let within = match (limit, gap) {
                (Some(limit), Some(gap)) => gap <= limit,
                _ => true,
            };
            let found = result
                .iter()
                .position(|&word| word_modern(lexicon, word, span) == target);
            if let (true, Some(position)) = (within, found) {
                let word = result.remove(position);
                result.insert(0, word);
            }
        }
    }
    let gaps = result
        .iter()
        .map(|&word| gap_of(&raws, original, word))
        .collect();
    (result, original_head, gaps)
}

fn gap_of(raws: &[(usize, u32)], original: Option<(u32, usize)>, word: Word) -> Option<u32> {
    let index = word.index()?;
    let (floor, _) = original?;
    let (_, raw) = raws.iter().find(|(known, _)| *known == index)?;
    Some(raw - floor)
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
        if self.whole {
            1
        } else {
            self.segments.len()
        }
    }

    pub fn candidate_count(&self, segment: usize) -> usize {
        self.own_count(segment) + usize::from(self.offers_whole(segment))
    }

    pub fn choice(&self, segment: usize) -> usize {
        if self.whole {
            self.own_count(segment)
        } else {
            self.choices.get(segment).copied().unwrap_or(0)
        }
    }

    fn own_count(&self, segment: usize) -> usize {
        self.candidates.get(segment).map(Vec::len).unwrap_or(0)
    }

    fn offers_whole(&self, segment: usize) -> bool {
        segment == 0
            && self.segments.len() > 1
            && self.reading.chars().count() <= WHOLE_LIMIT
            && self.reading.chars().all(unknown::is_kana)
    }

    fn candidate(&self, segment: usize, candidate: usize) -> Option<(Word, &str)> {
        let list = self.candidates.get(segment)?;
        if candidate == list.len() && self.offers_whole(segment) {
            return Some((Word::Katakana, &self.reading));
        }
        let span = self.segments.get(segment)?;
        Some((*list.get(candidate)?, &self.reading[span.begin..span.end]))
    }

    pub fn word(&self, segment: usize) -> Option<Word> {
        let (word, _) = self.candidate(segment, self.choice(segment))?;
        Some(word)
    }

    pub fn entry(&self, segment: usize) -> Option<usize> {
        self.word(segment)?.index()
    }

    pub fn candidate_modern(&self, lexicon: &Lexicon, segment: usize) -> Option<String> {
        self.candidate_modern_at(lexicon, segment, self.choice(segment))
    }

    pub fn candidate_modern_at(
        &self,
        lexicon: &Lexicon,
        segment: usize,
        candidate: usize,
    ) -> Option<String> {
        let (word, reading) = self.candidate(segment, candidate)?;
        Some(match word {
            Word::Known(index) => lexicon.entry(index).modern.to_string(),
            word => word_surface(lexicon, word, reading, Profile::Gendai),
        })
    }

    pub fn original_head_modern(&self, lexicon: &Lexicon, segment: usize) -> Option<String> {
        let position = self.segments.get(segment)?;
        let reading = &self.reading[position.begin..position.end];
        let word = *self.original_heads.get(segment)?;
        Some(word_modern(lexicon, word, reading))
    }

    pub fn correction(
        &self,
        lexicon: &Lexicon,
        scorer: &dyn Scorer,
        segment: usize,
        modern: &str,
    ) -> Option<(String, Option<u32>)> {
        let position = *self.segments.get(segment)?;
        let context = *self.contexts.get(segment)?;
        let reading = &self.reading[position.begin..position.end];
        let (list, head, gaps) = ordered_candidates(
            lexicon,
            &self.reading,
            position,
            context,
            scorer,
            &NoPreference,
        );
        let original = word_modern(lexicon, head, reading);
        let limit = if modern == original {
            None
        } else {
            list.iter()
                .zip(&gaps)
                .filter(|(&word, _)| word_modern(lexicon, word, reading) == modern)
                .filter_map(|(_, gap)| *gap)
                .min()
        };
        Some((original, limit))
    }

    pub fn is_whole(&self) -> bool {
        self.whole
    }

    pub fn segment_reading(&self, segment: usize) -> &str {
        match self.candidate(segment, self.choice(segment)) {
            Some((_, reading)) => reading,
            None => "",
        }
    }

    pub fn remaining_reading(&self) -> &str {
        match self.segments.get(self.current) {
            Some(position) if !self.whole => &self.reading[position.end..],
            _ => "",
        }
    }

    pub fn text_through_current(&self, lexicon: &Lexicon, profile: Profile) -> String {
        let end = self.current.saturating_add(1).min(self.segment_count());
        (0..end)
            .map(|segment| self.surface(lexicon, segment, profile))
            .collect()
    }

    pub fn surface(&self, lexicon: &Lexicon, segment: usize, profile: Profile) -> String {
        self.candidate_surface(lexicon, segment, self.choice(segment), profile)
            .unwrap_or_default()
    }

    pub fn candidate_surface(
        &self,
        lexicon: &Lexicon,
        segment: usize,
        candidate: usize,
        profile: Profile,
    ) -> Option<String> {
        let (word, reading) = self.candidate(segment, candidate)?;
        Some(word_surface(lexicon, word, reading, profile))
    }

    pub fn text(&self, lexicon: &Lexicon, profile: Profile) -> String {
        (0..self.segment_count())
            .map(|segment| self.surface(lexicon, segment, profile))
            .collect()
    }

    pub fn choose_kana(&mut self, lexicon: &Lexicon, segment: usize, style: KanaStyle) -> bool {
        let reading = self.segment_reading(segment);
        let target = match style {
            KanaStyle::Hiragana => unknown::hiragana(reading),
            KanaStyle::Katakana => unknown::surface(reading),
        };
        let Some(index) = (0..self.candidate_count(segment)).find(|&index| {
            self.candidate(segment, index).is_some_and(|(word, span)| {
                span == reading && word_modern(lexicon, word, span) == target
            })
        }) else {
            return false;
        };
        self.choose(segment, index);
        true
    }

    pub fn choose(&mut self, segment: usize, candidate: usize) {
        if candidate < self.candidate_count(segment) {
            self.whole = candidate == self.own_count(segment);
            if !self.whole {
                self.choices[segment] = candidate;
            }
        }
    }

    pub fn cycle(&mut self, segment: usize) {
        let count = self.candidate_count(segment);
        if count > 0 {
            self.choose(segment, (self.choice(segment) + 1) % count);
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
        if delta == 0 || self.whole {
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
            self.original_heads.remove(position + 1);
            self.contexts.remove(position + 1);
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
        let context = context_of(&self.segments, position);
        let (list, original_head, _) = ordered_candidates(
            lexicon,
            &self.reading,
            self.segments[position],
            context,
            scorer,
            preference,
        );
        if !list.is_empty() {
            self.segments[position].word = original_head;
            match original_head.index() {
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
        self.original_heads[position] = original_head;
        self.contexts[position] = context;
    }
}
