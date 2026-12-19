//! Google Gemini `generateContent` (and `streamGenerateContent` for streamed replies).

mod request;
mod response;
mod stream;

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
        let reply = http::post_json(&url, &self.headers(), &self.body(request)).await?;
        self.log_usage(&reply["usageMetadata"]);
        extract_text(&reply)
    }

    async fn complete_streaming(
        &self,
        request: &StepRequest,
        on_text: &mut (dyn for<'s> FnMut(&'s str) + Send),
    ) -> Result<String> {
        let url = format!(
            "{}/models/{}:streamGenerateContent?alt=sse",
            self.base, self.model
        );
        let mut reply = stream::Reply::default();
        http::post_sse(&url, &self.headers(), &self.body(request), &mut |event| {
            if let Some(text) = reply.on_event(event)? {
                on_text(&text);
            }
            Ok(())
        })
        .await?;
        self.log_usage(&reply.usage);
        Ok(reply.text)
    }
}

impl Gemini {
    fn headers(&self) -> [(&'static str, String); 1] {
        [("x-goog-api-key", self.key.clone())]
    }

    fn body(&self, request: &StepRequest) -> serde_json::Value {
        let mut body = build_body(request);
        apply_tuning(&mut body, self.tuning);
        body
    }

    fn log_usage(&self, u: &serde_json::Value) {
        http::log_tokens(
            &self.name(),
            &u["promptTokenCount"],
            &u["cachedContentTokenCount"],
            &u["candidatesTokenCount"],
        );
    }
}
