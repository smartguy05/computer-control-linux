//! Sentence embeddings, for finding memories by meaning. Implemented in `cc-embed`.

use crate::error::Result;

/// Turns text into vectors whose cosine similarity reflects meaning. Calls block
/// (a few milliseconds each): run them off the async threads.
pub trait Embedder: Send + Sync {
    /// Identifies the model, so stored vectors from another one are not reused.
    fn id(&self) -> &str;
    /// One unit-length vector per text.
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>;
}
