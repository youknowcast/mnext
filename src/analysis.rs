use crate::convert::{
    best_path_range_with_cost, best_path_with_cost, word_modern, word_surface, NoPreference,
    Preference, Scorer, Segment, SuffixTable, Word,
};
use crate::lexicon::Lexicon;
use crate::number;
use crate::profile::Profile;
use crate::romaji::ReadingState;
use crate::symbols;
use crate::unknown;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone)]
struct CandidateDetail {
    target: Rc<ReadingState>,
    end: usize,
}

pub struct Analysis {
    pub reading: String,
    pub segments: Vec<Segment>,
    pub candidates: Vec<Vec<Word>>,
    pub choices: Vec<usize>,
    pub current: usize,
    pub cost: u32,
    sites: Vec<crate::romaji::NnSite>,
    details: Vec<Vec<CandidateDetail>>,
}

pub fn analyze(
    lexicon: &Lexicon,
    reading: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Analysis> {
    analyze_state(
        lexicon,
        ReadingState {
            reading: reading.to_string(),
            sites: Vec::new(),
        },
        scorer,
        preference,
    )
}

fn analyze_state(
    lexicon: &Lexicon,
    state: ReadingState,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Analysis> {
    let (path, cost) = best_path_with_cost(lexicon, &state.reading, scorer, &NoPreference)?;
    let base = Rc::new(state);
    let sets: Vec<CandidateSet> = (0..path.len())
        .map(|position| {
            candidates_for(
                lexicon, &base, &path, position, scorer, preference, cost, false,
            )
        })
        .collect();
    let candidates = sets.iter().map(|set| set.words.clone()).collect();
    let details = sets.into_iter().map(|set| set.details).collect();
    let choices = vec![0; path.len()];
    Some(Analysis {
        reading: base.reading.clone(),
        segments: path,
        candidates,
        choices,
        current: 0,
        cost,
        sites: base.sites.clone(),
        details,
    })
}

pub fn selected_reading(
    lexicon: &Lexicon,
    input: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<ReadingState> {
    let mut state = crate::romaji::to_kana_state(input, &[]);
    for index in 0..state.sites.len() {
        let anchor = state.sites[index].anchor;
        let limited = SitePreference {
            inner: preference,
            anchor,
        };
        let Some((_, current)) = best_path_with_cost(lexicon, &state.reading, scorer, &limited)
        else {
            continue;
        };
        let Some(candidate) = state.toggle(index) else {
            continue;
        };
        let Some((_, flipped)) = best_path_with_cost(lexicon, &candidate.reading, scorer, &limited)
        else {
            continue;
        };
        if flipped < current {
            state = candidate;
        }
    }
    Some(state)
}

struct SitePreference<'a> {
    inner: &'a dyn Preference,
    anchor: usize,
}

impl Preference for SitePreference<'_> {
    fn bonus(&self, reading: &str, modern: &str) -> u32 {
        self.inner.bonus(reading, modern)
    }

    fn bonus_at(&self, reading: &str, begin: usize, end: usize, modern: &str) -> u32 {
        if begin <= self.anchor && self.anchor + 'ん'.len_utf8() <= end {
            self.inner.bonus(&reading[begin..end], modern)
        } else {
            0
        }
    }
}

pub fn analyze_input(
    lexicon: &Lexicon,
    input: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Analysis> {
    let state = selected_reading(lexicon, input, scorer, preference)?;
    analyze_state(lexicon, state, scorer, preference)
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
    let state = Rc::new(ReadingState {
        reading: reading.to_string(),
        sites: Vec::new(),
    });
    let set = candidates_for(lexicon, &state, &[segment], 0, scorer, preference, 0, false);
    let head = *set.words.first()?;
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
        candidates: vec![set.words],
        choices: vec![0],
        current: 0,
        cost,
        sites: Vec::new(),
        details: vec![set.details],
    })
}

struct CandidateSet {
    words: Vec<Word>,
    details: Vec<CandidateDetail>,
}

struct AddedCandidate {
    full: u32,
    index: usize,
    target: Rc<ReadingState>,
    end: usize,
}

#[allow(clippy::too_many_arguments)]
fn candidates_for(
    lexicon: &Lexicon,
    base: &Rc<ReadingState>,
    segments: &[Segment],
    position: usize,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
    reference_cost: u32,
    exact_length: bool,
) -> CandidateSet {
    let Some(segment) = segments.get(position) else {
        return CandidateSet {
            words: Vec::new(),
            details: Vec::new(),
        };
    };
    let reading = &base.reading;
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

    let rest = tail_rest(lexicon, reading, segments, position, scorer, preference);
    let mut merged: Vec<(u32, bool, usize, Word, CandidateDetail)> = scored
        .iter()
        .map(|(cost, index)| {
            (
                cost.saturating_add(rest),
                false,
                *index,
                Word::known(*index),
                CandidateDetail {
                    target: base.clone(),
                    end: segment.end,
                },
            )
        })
        .collect();

    let mut current_moderns: Vec<String> = scored
        .iter()
        .map(|(_, index)| lexicon.entry(*index).modern.to_string())
        .collect();
    current_moderns.extend(
        literal_candidates(span, preference)
            .into_iter()
            .map(|(word, _)| word_modern(lexicon, word, span)),
    );
    if span.chars().any(unknown::is_kana) {
        for word in [Word::Hiragana, Word::Katakana] {
            let modern = word_modern(lexicon, word, span);
            if !current_moderns.contains(&modern) {
                current_moderns.push(modern);
            }
        }
    }

    let mut added_spans: Vec<(Rc<ReadingState>, usize)> = Vec::new();
    let mut suffix_cache: HashMap<(usize, bool), SuffixTable> = HashMap::new();
    for site_index in 0..base.sites.len() {
        let site = &base.sites[site_index];
        let anchor = site.anchor;
        if segment.begin > anchor && segment.begin != anchor + 'ん'.len_utf8() {
            continue;
        }
        let Some(alt) = base.toggle(site_index).map(Rc::new) else {
            continue;
        };
        let mut matches: Vec<(usize, usize)> = Vec::new();
        if segment.begin <= anchor {
            for (end, index) in lexicon.matches(&alt.reading, segment.begin) {
                if end >= anchor + 'ん'.len_utf8() + 'あ'.len_utf8() {
                    matches.push((end, index));
                }
            }
        } else {
            for (end, index) in lexicon.matches(&alt.reading, segment.begin) {
                matches.push((end, index));
            }
        }
        matches.sort_by_key(|(end, index)| (*end, *index));
        let mut candidates: Vec<AddedCandidate> = Vec::new();
        for (end, index) in matches {
            if exact_length && end - segment.begin != segment.end - segment.begin {
                continue;
            }
            let Some(candidate) = added_candidate(
                lexicon,
                &alt,
                segment.begin,
                end,
                index,
                previous,
                scorer,
                preference,
                reference_cost,
                &mut suffix_cache,
            ) else {
                continue;
            };
            candidates.push(candidate);
        }
        if candidates.is_empty() && !site.primary && segment.begin <= anchor {
            let end = anchor + 'ん'.len_utf8();
            if !exact_length || end - segment.begin == segment.end - segment.begin {
                for index in lexicon.candidates(&alt.reading, segment.begin, end) {
                    let Some(candidate) = added_candidate(
                        lexicon,
                        &alt,
                        segment.begin,
                        end,
                        index,
                        previous,
                        scorer,
                        preference,
                        reference_cost,
                        &mut suffix_cache,
                    ) else {
                        continue;
                    };
                    candidates.push(candidate);
                }
                candidates.sort_by_key(|candidate| (candidate.full, candidate.index));
                candidates.truncate(1);
            }
        }
        candidates.sort_by_key(|candidate| (candidate.full, candidate.index));
        for candidate in candidates {
            let modern = lexicon.entry(candidate.index).modern;
            if current_moderns.iter().any(|value| value == modern) {
                continue;
            }
            current_moderns.push(modern.to_string());
            added_spans.push((candidate.target.clone(), candidate.end));
            merged.push((
                candidate.full,
                true,
                candidate.index,
                Word::known(candidate.index),
                CandidateDetail {
                    target: candidate.target,
                    end: candidate.end,
                },
            ));
        }
    }
    merged.sort_by_key(|(full, added, index, _, _)| (*full, *added, *index));

    let mut result: Vec<Word> = Vec::new();
    let mut details: Vec<CandidateDetail> = Vec::new();
    for (_, _, _, word, detail) in merged {
        result.push(word);
        details.push(detail);
    }
    let has_dictionary = !result.is_empty();
    let mut seen: Vec<String> = result
        .iter()
        .map(|word| word_modern(lexicon, *word, span))
        .collect();
    let base_detail = CandidateDetail {
        target: base.clone(),
        end: segment.end,
    };
    if span.chars().any(unknown::is_kana) {
        let kana = if has_dictionary {
            [Word::Hiragana, Word::Katakana]
        } else {
            [Word::Katakana, Word::Hiragana]
        };
        for word in kana {
            push_kana(
                lexicon,
                segment.begin,
                word,
                base_detail.clone(),
                &mut seen,
                &mut result,
                &mut details,
            );
        }
    }

    let mut literals = literal_candidates(span, preference);
    literals.sort_by_key(|(_, cost)| *cost);
    for (word, _) in literals {
        result.push(word);
        details.push(base_detail.clone());
    }

    if !added_spans.is_empty() {
        for (target, end) in &added_spans {
            for word in [Word::Hiragana, Word::Katakana] {
                push_kana(
                    lexicon,
                    segment.begin,
                    word,
                    CandidateDetail {
                        target: target.clone(),
                        end: *end,
                    },
                    &mut seen,
                    &mut result,
                    &mut details,
                );
            }
        }
    } else if !has_dictionary && span.chars().any(unknown::is_kana) {
        for site_index in 0..base.sites.len() {
            let site = &base.sites[site_index];
            let Some(alt) = base.toggle(site_index).map(Rc::new) else {
                continue;
            };
            let shift = site.other_tail().len() as isize - site.current_tail().len() as isize;
            let tail_end = site.anchor + 'ん'.len_utf8() + site.current_tail().len();
            let end = if segment.end >= tail_end {
                (segment.end as isize + shift) as usize
            } else {
                segment.end
            };
            if end <= segment.begin || end > alt.reading.len() || !alt.reading.is_char_boundary(end)
            {
                continue;
            }
            for word in [Word::Katakana, Word::Hiragana] {
                push_kana(
                    lexicon,
                    segment.begin,
                    word,
                    CandidateDetail {
                        target: alt.clone(),
                        end,
                    },
                    &mut seen,
                    &mut result,
                    &mut details,
                );
            }
        }
    }

    if result.is_empty() {
        result.push(Word::Katakana);
        details.push(base_detail);
    }
    CandidateSet {
        words: result,
        details,
    }
}

#[allow(clippy::too_many_arguments)]
fn added_candidate(
    lexicon: &Lexicon,
    target: &Rc<ReadingState>,
    begin: usize,
    end: usize,
    index: usize,
    previous: Option<Segment>,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
    reference_cost: u32,
    cache: &mut HashMap<(usize, bool), SuffixTable>,
) -> Option<AddedCandidate> {
    let entry = lexicon.entry(index);
    let candidate = Segment {
        word: Word::known(index),
        begin,
        end,
        lid: entry.lid,
        rid: entry.rid,
    };
    let connect = scorer.connect(previous, candidate);
    if entry.cost.saturating_add(connect) > reference_cost.saturating_add(3_000) {
        return None;
    }
    let suffix = suffix_cost(lexicon, target, candidate, scorer, preference, cache, true)?;
    let span = &target.reading[begin..end];
    let full = entry
        .cost
        .saturating_sub(preference.bonus(span, entry.modern))
        .saturating_add(connect)
        .saturating_add(suffix);
    let plain = suffix_cost(
        lexicon,
        target,
        candidate,
        scorer,
        &NoPreference,
        cache,
        false,
    )?;
    let no_discount = entry.cost.saturating_add(connect).saturating_add(plain);
    if no_discount > reference_cost.saturating_add(3_000) {
        return None;
    }
    Some(AddedCandidate {
        full,
        index,
        target: target.clone(),
        end,
    })
}

fn push_kana(
    lexicon: &Lexicon,
    begin: usize,
    word: Word,
    detail: CandidateDetail,
    seen: &mut Vec<String>,
    result: &mut Vec<Word>,
    details: &mut Vec<CandidateDetail>,
) {
    let modern = word_modern(lexicon, word, &detail.target.reading[begin..detail.end]);
    if !seen.contains(&modern) {
        seen.push(modern);
        result.push(word);
        details.push(detail);
    }
}

#[allow(clippy::too_many_arguments)]
fn suffix_cost(
    lexicon: &Lexicon,
    state: &Rc<ReadingState>,
    segment: Segment,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
    cache: &mut HashMap<(usize, bool), SuffixTable>,
    with_preference: bool,
) -> Option<u32> {
    if segment.end == state.reading.len() {
        return Some(scorer.finish(Some(segment)));
    }
    let key = (Rc::as_ptr(state) as usize, with_preference);
    cache
        .entry(key)
        .or_insert_with(|| SuffixTable::build(lexicon, &state.reading, scorer, preference));
    cache
        .get(&key)?
        .cost(segment, segment.end, scorer, state.reading.len())
}

fn tail_rest(
    lexicon: &Lexicon,
    reading: &str,
    segments: &[Segment],
    position: usize,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> u32 {
    let mut cost: u32 = 0;
    for index in position + 1..segments.len() {
        let segment = segments[index];
        let span = &reading[segment.begin..segment.end];
        cost = cost.saturating_add(match segment.word {
            Word::Known(entry) => {
                let value = lexicon.entry(entry);
                value
                    .cost
                    .saturating_sub(preference.bonus(span, value.modern))
            }
            _ => span.chars().count() as u32 * unknown::COST_PER_CHAR,
        });
        if let Some(following) = segments.get(index + 1) {
            cost = cost.saturating_add(scorer.connect(Some(segment), *following));
        } else {
            cost = cost.saturating_add(scorer.finish(Some(segment)));
        }
    }
    cost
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
        let word = self.word(segment)?;
        match word {
            Word::Known(index) => Some(lexicon.entry(index).modern.to_string()),
            _ => Some(word_surface(
                lexicon,
                word,
                self.candidate_reading(segment, self.choices[segment]),
                Profile::Gendai,
            )),
        }
    }

    fn candidate_reading(&self, segment: usize, candidate: usize) -> &str {
        let Some(begin) = self.segments.get(segment).map(|span| span.begin) else {
            return "";
        };
        let Some(detail) = self
            .details
            .get(segment)
            .and_then(|list| list.get(candidate))
        else {
            return "";
        };
        &detail.target.reading[begin..detail.end]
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
        Some(word_surface(
            lexicon,
            word,
            self.candidate_reading(segment, candidate),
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
        let count = list.len();
        if let Some(index) = (0..count).find(|candidate| {
            word_modern(
                lexicon,
                list[*candidate],
                self.candidate_reading(segment, *candidate),
            ) == target
        }) {
            self.choices[segment] = index;
            return true;
        }
        let word = match style {
            KanaStyle::Hiragana => Word::Hiragana,
            KanaStyle::Katakana => Word::Katakana,
        };
        let detail = CandidateDetail {
            target: Rc::new(ReadingState {
                reading: self.reading.clone(),
                sites: self.sites.clone(),
            }),
            end: position.end,
        };
        self.candidates[segment].push(word);
        self.details[segment].push(detail);
        self.choices[segment] = count;
        true
    }

    pub fn choose(&mut self, segment: usize, candidate: usize) {
        if let Some(list) = self.candidates.get(segment) {
            if candidate < list.len() {
                self.choices[segment] = candidate;
            }
        }
    }

    pub fn select(
        &mut self,
        lexicon: &Lexicon,
        scorer: &dyn Scorer,
        preference: &dyn Preference,
        segment: usize,
        candidate: usize,
    ) {
        let Some(detail) = self
            .details
            .get(segment)
            .and_then(|list| list.get(candidate))
            .map(|detail| (detail.target.clone(), detail.end))
        else {
            return;
        };
        let Some(position) = self.segments.get(segment).copied() else {
            return;
        };
        let (target, end) = detail;
        if end <= position.begin || end > target.reading.len() {
            return;
        }
        let chosen = self.candidates[segment][candidate];
        let (lid, rid) = match chosen.index() {
            Some(index) => {
                let entry = lexicon.entry(index);
                (entry.lid, entry.rid)
            }
            None => (unknown::GENERAL_NOUN_LID, unknown::GENERAL_NOUN_RID),
        };
        if target.reading == self.reading && end == self.segments[segment].end {
            self.choices[segment] = candidate;
            self.segments[segment].word = chosen;
            self.segments[segment].lid = lid;
            self.segments[segment].rid = rid;
            return;
        }
        let Some((tail, _)) = best_path_range_with_cost(
            lexicon,
            &target.reading,
            end,
            target.reading.len(),
            scorer,
            &NoPreference,
            Some(Segment {
                word: chosen,
                begin: position.begin,
                end,
                lid,
                rid,
            }),
        ) else {
            return;
        };

        self.reading = target.reading.clone();
        self.sites = target.sites.clone();
        self.segments.truncate(segment + 1);
        self.candidates.truncate(segment + 1);
        self.details.truncate(segment + 1);
        self.choices.truncate(segment + 1);
        self.segments[segment].end = end;
        self.segments[segment].word = chosen;
        self.segments[segment].lid = lid;
        self.segments[segment].rid = rid;
        self.choices[segment] = candidate;

        let reference = best_path_with_cost(lexicon, &target.reading, scorer, &NoPreference)
            .map(|(_, cost)| cost)
            .unwrap_or(self.cost);
        self.cost = reference;
        for (offset, span) in tail.iter().enumerate() {
            self.segments.push(*span);
            let position = segment + 1 + offset;
            let set = candidates_for(
                lexicon,
                &target,
                &self.segments,
                position,
                scorer,
                preference,
                reference,
                false,
            );
            self.candidates.push(set.words);
            self.details.push(set.details);
            self.choices.push(0);
        }
        self.current = self.current.min(self.segment_count().saturating_sub(1));
    }

    pub fn cycle(
        &mut self,
        lexicon: &Lexicon,
        scorer: &dyn Scorer,
        preference: &dyn Preference,
        segment: usize,
    ) {
        if let Some(list) = self.candidates.get(segment) {
            if !list.is_empty() {
                let candidate = (self.choices[segment] + 1) % list.len();
                self.select(lexicon, scorer, preference, segment, candidate);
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
            self.details.remove(position + 1);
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
        let base = Rc::new(ReadingState {
            reading: self.reading.clone(),
            sites: self.sites.clone(),
        });
        let set = candidates_for(
            lexicon,
            &base,
            &self.segments,
            position,
            scorer,
            preference,
            self.cost,
            true,
        );
        if let Some(head) = set.words.first().copied() {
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
        self.candidates[position] = set.words;
        self.details[position] = set.details;
        self.choices[position] = 0;
    }
}
