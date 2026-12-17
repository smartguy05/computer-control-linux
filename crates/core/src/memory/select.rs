//! Which memories fit a request: search by meaning (vectors) and by words together.
//!
//! Vectors find "vegetarian" for "dinner"; words find names and file names, which
//! vectors are poor at. Shared words add a little to the similarity: merging the two
//! rankings as equals did worse on realistic requests (37 instead of 40 of 41 found).

use std::collections::HashSet;

/// Lowest cosine similarity that counts as a match. Scores of wanted and unrelated
/// pairs overlap (`crates/embed/tests/quality.rs`), so this only drops clear misses
/// and the small result limit does the rest.
pub const FLOOR: f32 = 0.53;

/// What each shared word adds, for at most two words.
const WORD_BONUS: f32 = 0.08;

/// Words too common to say anything about a match.
const STOP: [&str; 62] = [
    "the", "a", "an", "my", "me", "i", "is", "to", "of", "on", "in", "for", "and", "or", "this",
    "that", "it", "its", "what", "how", "do", "does", "did", "s", "t", "m", "some", "should",
    "from", "with", "at", "be", "was", "are", "can", "could", "you", "your", "please", "open",
    "show", "find", "get", "make", "user", "up", "have", "has", "when", "where", "who", "will",
    "file", "app", "like", "likes", "use", "time", "now", "there", "not", "im",
];

/// Something that can be found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    pub text: String,
    /// `None` when there is no embedding model: words only.
    pub vector: Option<Vec<f32>>,
}

fn words(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 1 && !STOP.contains(w))
        .map(|w| match w.strip_suffix('s') {
            Some(stem) if stem.len() > 2 => stem.to_string(),
            _ => w.to_string(),
        })
        .collect()
}

/// Cosine similarity of unit-length vectors.
pub fn similarity(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Indices of at most `limit` items that fit `request`, best first.
pub fn search(request: &str, vector: Option<&[f32]>, items: &[Item], limit: usize) -> Vec<usize> {
    let wanted = words(request);
    let mut hits: Vec<(f32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| {
            let have = words(&item.text);
            let common = have.intersection(&wanted).count();
            let close = match (&item.vector, vector) {
                (Some(v), Some(q)) => similarity(v, q),
                _ => 0.0,
            };
            // Among equals, the shorter text is the closer match.
            let score = close + common.min(2) as f32 * WORD_BONUS - have.len() as f32 * 1e-4;
            (common > 0 || close >= FLOOR).then_some((score, i))
        })
        .collect();
    hits.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().take(limit).map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(text: &str, v: [f32; 2]) -> Item {
        Item {
            text: text.into(),
            vector: Some(v.into()),
        }
    }

    #[test]
    fn finds_by_meaning_and_by_name() {
        let items = [
            item("is vegetarian", [1.0, 0.0]),
            item("The cat is called Mochi", [0.0, 1.0]),
            item("drives a Subaru", [-1.0, 0.0]),
        ];
        assert_eq!(search("dinner", Some(&[0.9, 0.1]), &items, 5), [0]);
        // The name wins although the vector points elsewhere.
        let hits = search("photos of Mochi", Some(&[0.6, 0.0]), &items, 5);
        assert!(hits.contains(&1), "{hits:?}");
        assert!(search("scroll down", Some(&[0.0, -1.0]), &items, 5).is_empty());
    }

    #[test]
    fn works_without_vectors() {
        let items: Vec<Item> = ["Budget 2026 xlsx", "holiday photos"]
            .map(|t| Item {
                text: t.into(),
                vector: None,
            })
            .into();
        assert_eq!(search("open my budget", None, &items, 5), [0]);
        assert_eq!(search("the photo", None, &items, 5), [1]);
        assert!(search("open the file", None, &items, 5).is_empty());
    }
}
