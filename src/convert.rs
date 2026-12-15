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

pub struct Joint {
    pub begin: usize,
    pub tail: usize,
    pub end: usize,
    pub bonus: u32,
}

pub trait Preference {
    fn bonus(&self, reading: &str, modern: &str) -> u32;

    fn bonus_at(&self, reading: &str, begin: usize, end: usize, modern: &str) -> u32 {
        self.bonus(&reading[begin..end], modern)
    }

    fn joints(&self) -> &[Joint] {
        &[]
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
    best_path_after(lexicon, reading, None, scorer, preference)
}

pub fn best_path_after(
    lexicon: &Lexicon,
    reading: &str,
    left: Option<Segment>,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<(Vec<Segment>, u32)> {
    let start = left.map_or(0, |segment| segment.end);
    if left.is_some() && start == reading.len() {
        return Some((Vec::new(), scorer.finish(left)));
    }
    [false, true].into_iter().find_map(|with_unknown| {
        let (nodes, by_begin) = lattice(lexicon, reading, start, preference, with_unknown);
        let joints = preference.joints();
        search(
            &nodes,
            &by_begin,
            left,
            start,
            reading.len(),
            scorer,
            joints,
        )
    })
}

pub struct Tails {
    nodes: Vec<Node>,
    by_begin: Vec<Vec<usize>>,
    best: Vec<u32>,
}

impl Tails {
    pub fn new(lexicon: &Lexicon, reading: &str, scorer: &dyn Scorer) -> Tails {
        let (nodes, by_begin) = lattice(lexicon, reading, 0, &NoPreference, true);
        let best = vec![u32::MAX; nodes.len()];
        let mut tails = Tails {
            nodes,
            by_begin,
            best,
        };
        for index in (0..reading.len())
            .rev()
            .flat_map(|begin| tails.by_begin[begin].clone())
        {
            let node = tails.nodes[index];
            tails.best[index] = node.cost.saturating_add(tails.after(node.segment, scorer));
        }
        tails
    }

    pub fn after(&self, left: Segment, scorer: &dyn Scorer) -> u32 {
        if left.end + 1 == self.by_begin.len() {
            return scorer.finish(Some(left));
        }
        self.by_begin[left.end]
            .iter()
            .map(|&index| {
                self.best[index]
                    .saturating_add(scorer.connect(Some(left), self.nodes[index].segment))
            })
            .min()
            .unwrap_or(u32::MAX)
    }
}

type Lattice = (Vec<Node>, Vec<Vec<usize>>);

#[allow(clippy::needless_range_loop)]
fn lattice(
    lexicon: &Lexicon,
    reading: &str,
    start: usize,
    preference: &dyn Preference,
    with_unknown: bool,
) -> Lattice {
    let mut nodes: Vec<Node> = Vec::new();
    let mut by_begin: Vec<Vec<usize>> = vec![Vec::new(); reading.len() + 1];

    for begin in start..reading.len() {
        if !reading.is_char_boundary(begin) {
            continue;
        }
        for (end, entry) in lexicon.matches(reading, begin) {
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
        for begin in start..reading.len() {
            if !reading.is_char_boundary(begin) || !by_begin[begin].is_empty() {
                continue;
            }
            let mut end = begin;
            if let Some(limit) = literal_end(reading, begin) {
                end = limit;
            } else {
                while end < reading.len() {
                    end += reading[end..].chars().next().map_or(1, char::len_utf8);
                    if end < reading.len()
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

    (nodes, by_begin)
}

fn search(
    nodes: &[Node],
    by_begin: &[Vec<usize>],
    left: Option<Segment>,
    start: usize,
    length: usize,
    scorer: &dyn Scorer,
    joints: &[Joint],
) -> Option<(Vec<Segment>, u32)> {
    let mut best: Vec<u32> = vec![u32::MAX; nodes.len()];
    let mut from: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut by_end: Vec<Vec<usize>> = vec![Vec::new(); length + 1];

    for begin in start..=length {
        let here: Vec<&Joint> = joints.iter().filter(|joint| joint.tail == begin).collect();
        let step = |before: u32, left: Option<Segment>, node: Node| {
            let bonus = here
                .iter()
                .find(|joint| {
                    joint.end == node.segment.end
                        && left.is_some_and(|left| left.begin == joint.begin)
                })
                .map_or(0, |joint| joint.bonus);
            (before + node.cost + scorer.connect(left, node.segment)).saturating_sub(bonus)
        };
        for index in by_begin[begin].clone() {
            let node = nodes[index];
            if begin == start {
                best[index] = step(0, left, node);
            } else {
                for previous in by_end[begin].clone() {
                    let cost = step(best[previous], Some(nodes[previous].segment), node);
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
    for index in by_end[length].clone() {
        let cost = best[index] + scorer.finish(Some(nodes[index].segment));
        if terminal.is_none_or(|(lowest, _)| cost < lowest) {
            terminal = Some((cost, index));
        }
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
