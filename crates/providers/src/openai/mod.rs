//! OpenAI Chat Completions, also used for OpenAI-compatible servers
//! (Ollama, LM Studio, vLLM, llama.cpp server, OpenRouter…) via `endpoint`.

mod request;
mod response;
mod search;

pub use request::{apply_tuning, build_body};
pub use response::extract_text;
pub use search::WebSearch;

use crate::{catalog, http};
use async_trait::async_trait;
use cc_core::Result;
use cc_core::config::ProviderKind;
use cc_core::traits::{ChatModel, StepRequest};

pub const DEFAULT_BASE: &str = "https://api.openai.com/v1";

/// A Chat Completions client.
pub struct OpenAi {
    key: String,
    model: String,
    base: String,
    /// `response_format: json_object` is skipped for servers that reject it.
    official: bool,
    tuning: cc_core::config::Tuning,
}

impl OpenAi {
    /// `base` is the API root that contains `/chat/completions`, e.g. `http://localhost:11434/v1`.
    pub fn new(key: String, model: String, base: Option<String>) -> Self {
        let official = base.is_none();
        let base = base.unwrap_or_else(|| DEFAULT_BASE.into());
        let base = base
            .trim_end_matches('/')
            .trim_end_matches("/chat/completions")
            .to_string();
        Self {
            key,
            model,
            base,
            official,
            tuning: Default::default(),
        }
    }

    /// Use these speed settings (reasoning effort, priority processing).
    pub fn with_tuning(mut self, tuning: cc_core::config::Tuning) -> Self {
        self.tuning = tuning;
        self
    }
}

#[async_trait]
impl ChatModel for OpenAi {
    fn name(&self) -> String {
        format!("openai/{}", self.model)
    }
    fn supports_vision(&self) -> bool {
        catalog::supports_vision(ProviderKind::OpenAi, &self.model)
    }
    async fn complete(&self, request: &StepRequest) -> Result<String> {
        let mut body = build_body(&self.model, request, self.official);
        apply_tuning(&mut body, self.tuning, self.official);
        let mut headers = Vec::new();
        if !self.key.is_empty() {
            headers.push(("authorization", format!("Bearer {}", self.key)));
        }
        let reply =
            http::post_json(&format!("{}/chat/completions", self.base), &headers, &body).await?;
        let u = &reply["usage"];
        http::log_tokens(
            &self.name(),
            &u["prompt_tokens"],
            &u["prompt_tokens_details"]["cached_tokens"],
            &u["completion_tokens"],
        );
        extract_text(&reply)
    }
}
