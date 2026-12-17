//! Embeddings of everything that can be found, cached in `vectors.bin`. The file can
//! be deleted at any time: vectors are computed again when they are needed.

use crate::error::Result;
use crate::store_file::write_private;
use crate::traits::Embedder;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// Start over beyond this many (old texts are never looked up again).
const MAX: usize = 4_000;

pub struct Vectors {
    path: PathBuf,
    known: Mutex<Option<HashMap<u64, Vec<f32>>>>,
}

/// FNV-1a: the same in every build, unlike the standard hasher.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// `model id \n dimension \n` then records of a hash and the vector, little-endian.
fn encode(model: &str, known: &HashMap<u64, Vec<f32>>) -> Vec<u8> {
    let dim = known.values().next().map_or(0, Vec::len);
    let mut out = format!("{model}\n{dim}\n").into_bytes();
    for (h, v) in known {
        out.extend(h.to_le_bytes());
        out.extend(v.iter().flat_map(|f| f.to_le_bytes()));
    }
    out
}

fn decode(model: &str, data: &[u8]) -> Option<HashMap<u64, Vec<f32>>> {
    let mut parts = data.splitn(3, |b| *b == b'\n');
    if parts.next()? != model.as_bytes() {
        return None;
    }
    let dim: usize = std::str::from_utf8(parts.next()?).ok()?.parse().ok()?;
    let body = parts.next()?;
    let size = 8 + dim.checked_mul(4)?;
    if dim == 0 || !body.len().is_multiple_of(size) {
        return None;
    }
    body.chunks_exact(size)
        .map(|r| {
            let h = u64::from_le_bytes(r[..8].try_into().ok()?);
            let v = r[8..]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c))
                .collect();
            Some((h, v))
        })
        .collect()
}

impl Vectors {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            known: Mutex::new(None),
        }
    }

    /// The vector of each text. At most `budget` new ones are computed now; the rest
    /// come back as `None` until a later call.
    pub fn get(
        &self,
        e: &dyn Embedder,
        texts: &[String],
        budget: usize,
    ) -> Result<Vec<Option<Vec<f32>>>> {
        let mut guard = self.known.lock().unwrap();
        let known = guard.get_or_insert_with(|| {
            std::fs::read(&self.path)
                .ok()
                .and_then(|d| decode(e.id(), &d))
                .unwrap_or_default()
        });
        let mut new: Vec<String> = Vec::new();
        for t in texts {
            if new.len() < budget && !known.contains_key(&hash(t)) && !new.contains(t) {
                new.push(t.clone());
            }
        }
        if !new.is_empty() {
            let vectors = e.embed(&new)?;
            if known.len() + new.len() > MAX {
                known.clear();
            }
            known.extend(new.iter().map(|t| hash(t)).zip(vectors));
            if let Err(e) = write_private(&self.path, &encode(e.id(), known)) {
                tracing::warn!("could not save {}: {e}", self.path.display());
            }
        }
        Ok(texts.iter().map(|t| known.get(&hash(t)).cloned()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::MockEmbedder;

    #[test]
    fn computes_once_and_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectors.bin");
        let e = MockEmbedder::default();
        let texts = ["dinner", "car", "dinner"].map(String::from);
        let first = Vectors::new(&path).get(&e, &texts, 10).unwrap();
        assert_eq!(e.count(), 2);
        assert_eq!(Vectors::new(&path).get(&e, &texts, 10).unwrap(), first);
        assert_eq!(e.count(), 2, "read back from the file");
    }

    #[test]
    fn respects_the_budget_and_ignores_damage() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectors.bin");
        std::fs::write(&path, b"mock\n4\ngarbage").unwrap();
        let e = MockEmbedder::default();
        let v = Vectors::new(&path);
        let texts = ["a", "b", "c"].map(String::from);
        let got = v.get(&e, &texts, 2).unwrap();
        assert_eq!(got.iter().flatten().count(), 2);
        let got = v.get(&e, &texts, 2).unwrap();
        assert_eq!(got.iter().flatten().count(), 3);
    }
}
