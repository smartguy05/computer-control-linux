//! Google Gemini `generateContent`.

mod request;
mod response;

pub use request::{apply_tuning, build_body};
pub use response::extract_text;

use crate::{catalog, http};
use async_trait::async_trait;
use cc_core::Result;
use cc_core::config::ProviderKind;
use cc_core::traits::{ChatModel, StepRequest};

pub const DEFAULT_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";

/// Gemini chat client. The key goes in the `x-goog-api-key` header, never the URL.
pub struct Gemini {
    key: String,
    model: String,
    base: String,
    tuning: cc_core::config::Tuning,
}

impl Gemini {
    pub fn new(key: String, model: String, base: Option<String>) -> Self {
        let base = base
            .unwrap_or_else(|| DEFAULT_BASE.into())
            .trim_end_matches('/')
            .to_string();
        Self {
            key,
            model,
            base,
            tuning: Default::default(),
        }
    }

    /// Use these speed settings (thinking level; Gemini has no priority option).
    pub fn with_tuning(mut self, tuning: cc_core::config::Tuning) -> Self {
        if tuning.priority {
            tracing::info!("model.priority has no effect with Gemini");
        }
        self.tuning = tuning;
        self
    }
}

#[async_trait]
impl ChatModel for Gemini {
    fn name(&self) -> String {
        format!("gemini/{}", self.model)
    }
    fn supports_vision(&self) -> bool {
        catalog::supports_vision(ProviderKind::Gemini, &self.model)
    }
    async fn complete(&self, request: &StepRequest) -> Result<String> {
        let url = format!("{}/models/{}:generateContent", self.base, self.model);
        let mut body = build_body(request);
        apply_tuning(&mut body, self.tuning);
        let reply = http::post_json(&url, &[("x-goog-api-key", self.key.clone())], &body).await?;
        let u = &reply["usageMetadata"];
        http::log_tokens(
            &self.name(),
            &u["promptTokenCount"],
            &u["cachedContentTokenCount"],
            &u["candidatesTokenCount"],
        );
        extract_text(&reply)
    }
}
