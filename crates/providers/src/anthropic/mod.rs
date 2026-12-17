//! Anthropic Messages API (`POST /v1/messages`).

mod request;
mod response;

pub use request::build_body;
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
}

impl Anthropic {
    pub fn new(key: String, model: String, base: Option<String>) -> Self {
        let base = base
            .unwrap_or_else(|| DEFAULT_BASE.into())
            .trim_end_matches('/')
            .to_string();
        Self { key, model, base }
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
        let body = build_body(&self.model, request);
        let headers = [
            ("x-api-key", self.key.clone()),
            ("anthropic-version", API_VERSION.to_string()),
        ];
        let reply = http::post_json(&format!("{}/v1/messages", self.base), &headers, &body).await?;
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
