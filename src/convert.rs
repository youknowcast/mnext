use crate::lexicon::Lexicon;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub entry: usize,
    pub begin: usize,
    pub end: usize,
    pub lid: u16,
    pub rid: u16,
}

pub trait Preference {
    fn bonus(&self, reading: &str, modern: &str) -> u32;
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

pub fn best_path(
    lexicon: &Lexicon,
    reading: &str,
    scorer: &dyn Scorer,
    preference: &dyn Preference,
) -> Option<Vec<Segment>> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut by_begin: Vec<Vec<usize>> = vec![Vec::new(); reading.len() + 1];

    for begin in 0..reading.len() {
        if !reading.is_char_boundary(begin) {
            continue;
        }
        for (end, entry) in lexicon.matches(reading, begin) {
            let value = lexicon.entry(entry);
            let bonus = preference.bonus(&reading[begin..end], value.modern);
            by_begin[begin].push(nodes.len());
            nodes.push(Node {
                segment: Segment {
                    entry,
                    begin,
                    end,
                    lid: value.lid,
                    rid: value.rid,
                },
                cost: value.cost.saturating_sub(bonus),
            });
        }
    }

    let mut best: Vec<u32> = vec![u32::MAX; nodes.len()];
    let mut from: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut by_end: Vec<Vec<usize>> = vec![Vec::new(); reading.len() + 1];

    for begin in 0..=reading.len() {
        for index in by_begin[begin].clone() {
            let node = nodes[index];
            if begin == 0 {
                best[index] = node.cost + scorer.connect(None, node.segment);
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
    for index in by_end[reading.len()].clone() {
        let cost = best[index] + scorer.finish(Some(nodes[index].segment));
        if terminal.is_none_or(|(lowest, _)| cost < lowest) {
            terminal = Some((cost, index));
        }
    }

    let (_, last) = terminal?;
    let mut path = Vec::new();
    let mut cursor = Some(last);
    while let Some(index) = cursor {
        path.push(nodes[index].segment);
        cursor = from[index];
    }
    path.reverse();
    Some(path)
}
