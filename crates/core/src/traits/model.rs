//! Request/response model for one planning step against a chat LLM.

use crate::error::Result;
use async_trait::async_trait;

/// Who said a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

/// One earlier message in the conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatTurn {
    pub role: Role,
    pub text: String,
}

/// A JPEG image attached to the request (usually the screenshot).
#[derive(Debug, Clone, PartialEq)]
pub struct ImagePart {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Everything a provider needs for one step.
#[derive(Debug, Clone, PartialEq)]
pub struct StepRequest {
    /// System instructions (format rules, tools, safety).
    pub system: String,
    /// Earlier turns, oldest first.
    pub history: Vec<ChatTurn>,
    /// The current user message (request plus step context).
    pub user: String,
    /// Optional screenshot.
    pub image: Option<ImagePart>,
    /// Ask the provider for JSON output when it supports a JSON mode.
    pub json: bool,
    /// Upper bound on reply tokens.
    pub max_tokens: u32,
}

impl StepRequest {
    /// A text-only request with defaults.
    pub fn text(system: impl Into<String>, user: impl Into<String>) -> Self {
        Self {
            system: system.into(),
            history: Vec::new(),
            user: user.into(),
            image: None,
            json: true,
            max_tokens: 1024,
        }
    }
}

/// A chat model that answers one step with raw text (expected to hold a JSON action).
#[async_trait]
pub trait ChatModel: Send + Sync {
    /// Human-readable name, e.g. `anthropic/claude-sonnet-5-5`.
    fn name(&self) -> String;
    /// Whether the model accepts images.
    fn supports_vision(&self) -> bool;
    /// Run one step and return the raw reply text.
    async fn complete(&self, request: &StepRequest) -> Result<String>;

    /// Run one step, handing each piece of the reply to `on_text` as it arrives,
    /// and return the whole reply. Providers that cannot stream use the default:
    /// the whole reply as one piece.
    async fn complete_streaming(
        &self,
        request: &StepRequest,
        on_text: &mut (dyn for<'s> FnMut(&'s str) + Send),
    ) -> Result<String> {
        let reply = self.complete(request).await?;
        on_text(&reply);
        Ok(reply)
    }

    /// Open a connection to the provider ahead of a request, sending no user
    /// content and no key (called when the user starts talking). The default
    /// does nothing; failures are not errors anyone needs to hear about.
    async fn warm(&self) {}
}
