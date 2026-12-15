use crate::lexicon::Lexicon;
use crate::number;
use crate::profile::Profile;
use crate::symbols;
use crate::unknown;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Known(usize),
    Symbol(&'static str),
    Number(number::Style),
    Hiragana,
    Katakana,
}

impl Word {
    pub fn known(index: usize) -> Word {
        Word::Known(index)
    }

    pub fn index(self) -> Option<usize> {
        match self {
            Word::Known(index) => Some(index),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub word: Word,
    pub begin: usize,
    pub end: usize,
    pub lid: u16,
    pub rid: u16,
}

pub trait Preference {
    fn bonus(&self, reading: &str, modern: &str) -> u32;

    fn bonus_at(&self, reading: &str, begin: usize, end: usize, modern: &str) -> u32 {
        self.bonus(&reading[begin..end], modern)
    }
}

pub struct NoPreference;

impl Preference for NoPreference {
    fn bonus(&self, _reading: &str, _modern: &str) -> u32 {
        0
    }
}

pub trait Scorer {
    fn connect(&self, left: Option<Segment>, right: Segment) -> u32;

    fn finish(&self, _last: Option<Segment>) -> u32 {
        0
    }
}

pub struct NoContext;

impl Scorer for NoContext {
    fn connect(&self, _left: Option<Segment>, _right: Segment) -> u32 {
        0
    }
}

#[derive(Clone, Copy)]
struct Node {
    segment: Segment,
    cost: u32,
}

pub struct SuffixTable {
    best: Vec<Vec<(Segment, u32)>>,
}

impl SuffixTable {
    #[allow(clippy::needless_range_loop)]
    pub fn build(
        lexicon: &Lexicon,
        reading: &str,
        scorer: &dyn Scorer,
        preference: &dyn Preference,
    ) -> SuffixTable {
        let mut nodes: Vec<Node> = Vec::new();
        let mut starts: Vec<Vec<usize>> = vec![Vec::new(); reading.len() + 1];
        for begin in 0..reading.len() {
            if !reading.is_char_boundary(begin) {
                continue;
            }
            for (end, entry) in lexicon.matches(reading, begin) {
                let value = lexicon.entry(entry);
                let bonus = preference.bonus_at(reading, begin, end, value.modern);
                starts[begin].push(nodes.len());
                nodes.push(Node {
                    segment: Segment {
                        word: Word::known(entry),
                        begin,
                        end,
                        lid: value.lid,
                        rid: value.rid,
                    },
                    cost: value.cost.saturating_sub(bonus),
                });
            }
        }
        for begin in 0..reading.len() {
            if reading.is_char_boundary(begin) && starts[begin].is_empty() {
                let mut end = begin;
                if let Some(limit) = literal_end(reading, begin) {
                    end = limit;
                } else {
                    while end < reading.len() {
                        end += reading[end..].chars().next().map_or(1, char::len_utf8);
                        if end < reading.len()
                            && (!starts[end].is_empty() || literal_start(&reading[end..]))
                        {
                            break;
                        }
                    }
                }
                starts[begin].push(nodes.len());
                nodes.push(Node {
                    segment: Segment {
                        word: Word::Katakana,
                        begin,
                        end,
                        lid: unknown::GENERAL_NOUN_LID,
                        rid: unknown::GENERAL_NOUN_RID,
                    },
                    cost: reading[begin..end].chars().count() as u32 * unknown::COST_PER_CHAR,
                });
            }
        }

        let mut best_from: Vec<Option<u32>> = vec![None; nodes.len()];
        for begin in (0..reading.len()).rev() {
            for index in starts[begin].clone() {
                let node = nodes[index];
                let suffix = if node.segment.end == reading.len() {
                    Some(scorer.finish(Some(node.segment)))
                } else {
                    let mut lowest: Option<u32> = None;
                    for following in starts[node.segment.end].clone() {
                        let Some(following_best) = best_from[following] else {
                            continue;
                        };
                        let cost = scorer.connect(Some(node.segment), nodes[following].segment)
                            + following_best;
                        if lowest.is_none_or(|value| cost < value) {
                            lowest = Some(cost);
                        }
                    }
                    lowest
                };
                best_from[index] = suffix.map(|value| node.cost.saturating_add(value));
            }
        }

        let mut best: Vec<Vec<(Segment, u32)>> = vec![Vec::new(); reading.len() + 1];
        for begin in 0..reading.len() {
            for index in starts[begin].clone() {
                if let Some(value) = best_from[index] {
                    best[begin].push((nodes[index].segment, value));
                }
            }
        }
        SuffixTable { best }
    }

    pub fn cost(
        &self,
        left: Segment,
        begin: usize,
        scorer: &dyn Scorer,
        reading_len: usize,
    ) -> Option<u32> {
        if begin == reading_len {
            return Some(scorer.finish(Some(left)));
        }
        self.best
            .get(begin)?
            .iter()
            .fold(None, |lowest, (segment, value)| {
                let cost = scorer.connect(Some(left), *segment) + value;
                Some(lowest.map_or(cost, |current: u32| current.min(cost)))
            })
    }
}

pub fn word_surface(lexicon: &Lexicon, word: Word, reading: &str, profile: Profile) -> String {
    match word {
        Word::Known(index) => lexicon.surface(index, profile).to_string(),
        Word::Symbol(surface) => surface.to_string(),
        Word::Number(style) => number::surface(reading, style),
        Word::Hiragana => lexicon.hiragana_surface(reading, profile),
        Word::Katakana => unknown::surface(reading),
    }
}

pub fn word_modern(lexicon: &Lexicon, word: Word, reading: &str) -> String {
    match word {
        Word::Known(index) => lexicon.entry(index).modern.to_string(),
        Word::Symbol(surface) => surface.to_string(),
        Word::Number(style) => number::surface(reading, style),
        Word::Hiragana => unknown::hiragana(reading),
        Word::Katakana => unknown::surface(reading),
    }
}

fn literal_end(reading: &str, begin: usize) -> Option<usize> {
    let first = reading[begin..].chars().next()?;
    if first.is_ascii_digit() {
        let mut end = begin;
        while let Some(character) = reading[end..].chars().next() {
            if !character.is_ascii_digit() {
                break;
            }
            end += character.len_utf8();
        }
        Some(end)
    } else if symbols::is_key(first) {
        Some(begin + first.len_utf8())
    } else {
        None
    }
}

fn literal_start(reading: &str) -> bool {
    reading
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_digit() || symbols::is_key(character))
}

pub fn best_path(
    lexicon: &Lexicon,
    reading: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Vec<Segment>> {
    best_path_with_cost(lexicon, reading, scorer, preference).map(|(path, _)| path)
}

pub fn best_path_with_cost(
    lexicon: &Lexicon,
    reading: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<(Vec<Segment>, u32)> {
    best_path_range_with_cost(lexicon, reading, 0, reading.len(), scorer, preference, None)
}

pub fn best_path_range_with_cost(
    lexicon: &Lexicon,
    reading: &str,
    range_begin: usize,
    range_end: usize,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
    left: Option<Segment>,
) -> Option<(Vec<Segment>, u32)> {
    search(
        lexicon,
        reading,
        range_begin,
        range_end,
        scorer,
        preference,
        left,
        false,
    )
    .or_else(|| {
        search(
            lexicon,
            reading,
            range_begin,
            range_end,
            scorer,
            preference,
            left,
            true,
        )
    })
}

#[allow(clippy::too_many_arguments, clippy::needless_range_loop)]
fn search(
    lexicon: &Lexicon,
    reading: &str,
    range_begin: usize,
    range_end: usize,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
    left: Option<Segment>,
    with_unknown: bool,
) -> Option<(Vec<Segment>, u32)> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut by_begin: Vec<Vec<usize>> = vec![Vec::new(); reading.len() + 1];

    for begin in range_begin..range_end {
        if !reading.is_char_boundary(begin) {
            continue;
        }
        for (end, entry) in lexicon.matches(reading, begin) {
            if end > range_end {
                continue;
            }
            let value = lexicon.entry(entry);
            let bonus = preference.bonus_at(reading, begin, end, value.modern);
            by_begin[begin].push(nodes.len());
            nodes.push(Node {
                segment: Segment {
                    word: Word::known(entry),
                    begin,
                    end,
                    lid: value.lid,
                    rid: value.rid,
                },
                cost: value.cost.saturating_sub(bonus),
            });
        }
    }

    if with_unknown {
        for begin in range_begin..range_end {
            if !reading.is_char_boundary(begin) || !by_begin[begin].is_empty() {
                continue;
            }
            let mut end = begin;
            if let Some(limit) = literal_end(reading, begin) {
                end = limit.min(range_end);
            } else {
                while end < range_end {
                    end += reading[end..].chars().next().map_or(1, char::len_utf8);
                    if end < range_end
                        && (!by_begin[end].is_empty() || literal_start(&reading[end..]))
                    {
                        break;
                    }
                }
            }
            by_begin[begin].push(nodes.len());
            nodes.push(Node {
                segment: Segment {
                    word: Word::Katakana,
                    begin,
                    end,
                    lid: unknown::GENERAL_NOUN_LID,
                    rid: unknown::GENERAL_NOUN_RID,
                },
                cost: reading[begin..end].chars().count() as u32 * unknown::COST_PER_CHAR,
            });
        }
    }

    let mut best: Vec<u32> = vec![u32::MAX; nodes.len()];
    let mut from: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut by_end: Vec<Vec<usize>> = vec![Vec::new(); reading.len() + 1];

    for begin in range_begin..=range_end {
        for index in by_begin[begin].clone() {
            let node = nodes[index];
            if begin == range_begin {
                best[index] = node.cost + scorer.connect(left, node.segment);
            } else {
                for previous in by_end[begin].clone() {
                    let cost = best[previous]
                        + node.cost
                        + scorer.connect(Some(nodes[previous].segment), node.segment);
                    if cost < best[index] {
                        best[index] = cost;
                        from[index] = Some(previous);
                    }
                }
            }
            if best[index] != u32::MAX {
                by_end[node.segment.end].push(index);
            }
        }
    }

    let mut terminal: Option<(u32, usize)> = None;
    for index in by_end[range_end].clone() {
        let cost = best[index] + scorer.finish(Some(nodes[index].segment));
        if terminal.is_none_or(|(lowest, _)| cost < lowest) {
            terminal = Some((cost, index));
        }
    }

    if range_begin == range_end {
        return Some((Vec::new(), scorer.finish(left)));
    }

    let (cost, last) = terminal?;
    let mut path = Vec::new();
    let mut cursor = Some(last);
    while let Some(index) = cursor {
        path.push(nodes[index].segment);
        cursor = from[index];
    }
    path.reverse();
    Some((path, cost))
}
