//! What the app knows beyond the request: memories about the user.

use async_trait::async_trait;

/// Text added to the prompts of one turn. Either part may be empty.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContextParts {
    /// Goes into the system prompt. Stays the same until the memory changes, so
    /// providers can cache the prompt up to here.
    pub core: String,
    /// What fits this request. Goes into the user message.
    pub matches: String,
}

/// Asked once per turn.
#[async_trait]
pub trait TurnContext: Send + Sync {
    async fn render(&self, request: &str) -> ContextParts;
}
