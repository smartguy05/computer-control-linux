//! Quick yes/no judgements on text ("has the speaker finished?"). Implemented in
//! `cc-providers` (OpenAI's Decisions API).

use crate::error::Result;
use async_trait::async_trait;

/// Answers one yes/no question about some text with a probability.
#[async_trait]
pub trait Judge: Send + Sync {
    /// How likely (0..1) the condition in `question` is true of `input`.
    async fn probability(&self, input: &str, question: &str) -> Result<f32>;
}
