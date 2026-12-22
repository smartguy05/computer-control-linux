//! OpenAI Chat Completions, also used for OpenAI-compatible servers
//! (Ollama, LM Studio, vLLM, llama.cpp server, OpenRouter…) via `endpoint`.

mod decisions;
mod request;
mod response;
mod search;
mod stream;
pub mod transcribe;

pub use decisions::Decisions;
pub use request::{apply_tuning, build_body};
pub use response::extract_text;
pub use search::WebSearch;
pub use transcribe::{DEFAULT_TRANSCRIPTION_MODEL, Transcriptions};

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

    /// Send to `base` but keep treating it as the official API (a test server or
    /// a transparent proxy).
    pub fn with_base(mut self, base: String) -> Self {
        self.base = base.trim_end_matches('/').to_string();
        self
    }

    /// Use these speed settings (reasoning effort, priority processing).
    pub fn with_tuning(mut self, tuning: cc_core::config::Tuning) -> Self {
        self.tuning = tuning;
        self
    }
}

#[async_trait]
impl ChatModel for OpenAi {
    /// Opens the connection to the API's host: no key, no body.
    async fn warm(&self) {
        http::warm(&self.url()).await;
    }
    fn name(&self) -> String {
        format!("openai/{}", self.model)
    }
    fn supports_vision(&self) -> bool {
        catalog::supports_vision(ProviderKind::OpenAi, &self.model)
    }
    async fn complete(&self, request: &StepRequest) -> Result<String> {
        let body = self.body(request);
        let reply = http::post_json(&self.url(), &self.headers(), &body).await?;
        self.log_usage(&reply["usage"]);
        extract_text(&reply)
    }

    async fn complete_streaming(
        &self,
        request: &StepRequest,
        on_text: &mut (dyn for<'s> FnMut(&'s str) + Send),
    ) -> Result<String> {
        let mut body = self.body(request);
        body["stream"] = true.into();
        // Compatible servers may not know `stream_options`; they just log no usage.
        if self.official {
            body["stream_options"] = serde_json::json!({"include_usage": true});
        }
        let mut reply = stream::Reply::default();
        http::post_sse(&self.url(), &self.headers(), &body, &mut |event| {
            if let Some(text) = reply.on_event(event)? {
                on_text(&text);
            }
            Ok(())
        })
        .await?;
        self.log_usage(&reply.usage);
        reply.finish()
    }
}

impl OpenAi {
    fn url(&self) -> String {
        format!("{}/chat/completions", self.base)
    }

    fn headers(&self) -> Vec<(&'static str, String)> {
        let mut headers = Vec::new();
        if !self.key.is_empty() {
            headers.push(("authorization", format!("Bearer {}", self.key)));
        }
        headers
    }

    fn body(&self, request: &StepRequest) -> serde_json::Value {
        let mut body = build_body(&self.model, request, self.official);
        apply_tuning(&mut body, self.tuning, self.official);
        body
    }

    fn log_usage(&self, u: &serde_json::Value) {
        http::log_tokens(
            &self.name(),
            &u["prompt_tokens"],
            &u["prompt_tokens_details"]["cached_tokens"],
            &u["completion_tokens"],
        );
    }
}
