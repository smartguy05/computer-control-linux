//! Anthropic Messages API (`POST /v1/messages`).

mod request;
mod response;

pub use request::{apply_tuning, build_body};
pub use response::extract_text;

use crate::{catalog, http};
use async_trait::async_trait;
use cc_core::Result;
use cc_core::config::ProviderKind;
use cc_core::traits::{ChatModel, StepRequest};

pub const DEFAULT_BASE: &str = "https://api.anthropic.com";
pub const API_VERSION: &str = "2023-06-01";

/// Claude via the Messages API.
pub struct Anthropic {
    key: String,
    model: String,
    base: String,
    tuning: cc_core::config::Tuning,
    /// Fast mode was refused once (the model does not have it): stop asking.
    fast_refused: std::sync::atomic::AtomicBool,
}

impl Anthropic {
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
            fast_refused: Default::default(),
        }
    }

    /// Use these speed settings (effort, fast mode).
    pub fn with_tuning(mut self, tuning: cc_core::config::Tuning) -> Self {
        self.tuning = tuning;
        self
    }

    async fn post(&self, body: &serde_json::Value) -> Result<serde_json::Value> {
        let headers = [
            ("x-api-key", self.key.clone()),
            ("anthropic-version", API_VERSION.to_string()),
        ];
        http::post_json(&format!("{}/v1/messages", self.base), &headers, body).await
    }
}

#[async_trait]
impl ChatModel for Anthropic {
    fn name(&self) -> String {
        format!("anthropic/{}", self.model)
    }
    fn supports_vision(&self) -> bool {
        catalog::supports_vision(ProviderKind::Anthropic, &self.model)
    }
    async fn complete(&self, request: &StepRequest) -> Result<String> {
        use std::sync::atomic::Ordering;
        let mut body = build_body(&self.model, request);
        let mut tuning = self.tuning;
        tuning.priority &= !self.fast_refused.load(Ordering::Relaxed);
        apply_tuning(&mut body, tuning);
        let reply = match self.post(&body).await {
            // Only some models have fast mode, and its capacity is separate: on a
            // refusal, ask again at standard speed and stop asking for it.
            Err(e) if tuning.priority => {
                tracing::warn!("fast mode refused ({e}); using standard speed from now on");
                self.fast_refused.store(true, Ordering::Relaxed);
                if let Some(b) = body.as_object_mut() {
                    b.remove("speed");
                }
                self.post(&body).await?
            }
            r => r?,
        };
        let u = &reply["usage"];
        http::log_tokens(
            &self.name(),
            // Counted apart from the cached ones, unlike elsewhere.
            &(u["input_tokens"].as_u64().unwrap_or(0)
                + u["cache_read_input_tokens"].as_u64().unwrap_or(0))
            .into(),
            &u["cache_read_input_tokens"],
            &u["output_tokens"],
        );
        extract_text(&reply)
    }
}
