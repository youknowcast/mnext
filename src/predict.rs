use crate::convert::Preference;
use crate::lexicon::Lexicon;

pub const LIMIT: usize = 9;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prediction {
    pub index: usize,
    pub reading: String,
    pub modern: String,
}

pub fn predict(
    lexicon: &Lexicon,
    prefix: &str,
    preference: &dyn Preference,
    limit: usize,
) -> Vec<Prediction> {
    if prefix.is_empty() || limit == 0 {
        return Vec::new();
    }

    let capacity = limit.saturating_mul(3);
    let mut best: Vec<(u32, usize, &str, &str)> = Vec::with_capacity(capacity);

    lexicon.for_each_prefix_entry(prefix, |reading, index| {
        let entry = lexicon.entry(index);
        let cost = entry
            .cost
            .saturating_sub(preference.bonus(reading, entry.modern));
        let key = (cost, index);
        if best.len() == capacity && key >= (best[capacity - 1].0, best[capacity - 1].1) {
            return;
        }
        let position = best.partition_point(|item| (item.0, item.1) < key);
        best.insert(position, (cost, index, reading, entry.modern));
        best.truncate(capacity);
    });

    let mut result: Vec<Prediction> = Vec::with_capacity(limit);
    for (_, index, reading, modern) in best {
        if result.iter().any(|prediction| prediction.modern == modern) {
            continue;
        }
        result.push(Prediction {
            index,
            reading: reading.to_string(),
            modern: modern.to_string(),
        });
        if result.len() == limit {
            break;
        }
    }
    result
}
