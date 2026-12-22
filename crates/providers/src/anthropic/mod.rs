//! Anthropic Messages API (`POST /v1/messages`).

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
use std::sync::atomic::Ordering;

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
        http::post_json(&format!("{}/v1/messages", self.base), &self.headers(), body).await
    }

    fn headers(&self) -> [(&'static str, String); 2] {
        [
            ("x-api-key", self.key.clone()),
            ("anthropic-version", API_VERSION.to_string()),
        ]
    }

    /// The request body and the speed settings it asks for.
    fn body(&self, request: &StepRequest) -> (serde_json::Value, cc_core::config::Tuning) {
        let mut body = build_body(&self.model, request);
        let mut tuning = self.tuning;
        tuning.priority &= !self.fast_refused.load(Ordering::Relaxed);
        apply_tuning(&mut body, tuning);
        (body, tuning)
    }

    /// Fast mode was refused: stop asking for it, here and from now on.
    fn refuse_fast(&self, body: &mut serde_json::Value, e: &cc_core::CoreError) {
        tracing::warn!("fast mode refused ({e}); using standard speed from now on");
        self.fast_refused.store(true, Ordering::Relaxed);
        if let Some(b) = body.as_object_mut() {
            b.remove("speed");
        }
    }

    async fn post_stream(
        &self,
        body: &serde_json::Value,
        reply: &mut stream::Reply,
        on_text: &mut (dyn for<'s> FnMut(&'s str) + Send),
    ) -> Result<()> {
        let url = format!("{}/v1/messages", self.base);
        http::post_sse(&url, &self.headers(), body, &mut |event| {
            if let Some(text) = reply.on_event(event)? {
                on_text(&text);
            }
            Ok(())
        })
        .await
    }

    fn log_usage(&self, u: &serde_json::Value) {
        http::log_tokens(
            &self.name(),
            // Counted apart from the cached ones (read or written), unlike elsewhere.
            &(u["input_tokens"].as_u64().unwrap_or(0)
                + u["cache_read_input_tokens"].as_u64().unwrap_or(0)
                + u["cache_creation_input_tokens"].as_u64().unwrap_or(0))
            .into(),
            &u["cache_read_input_tokens"],
            &u["output_tokens"],
        );
    }
}

#[async_trait]
impl ChatModel for Anthropic {
    /// Opens the connection to the API's host: no key, no body.
    async fn warm(&self) {
        http::warm(&format!("{}/v1/messages", self.base)).await;
    }
    fn name(&self) -> String {
        format!("anthropic/{}", self.model)
    }
    fn supports_vision(&self) -> bool {
        catalog::supports_vision(ProviderKind::Anthropic, &self.model)
    }
    async fn complete(&self, request: &StepRequest) -> Result<String> {
        let (mut body, tuning) = self.body(request);
        let reply = match self.post(&body).await {
            // Only some models have fast mode, and its capacity is separate: on a
            // refusal, ask again at standard speed and stop asking for it.
            Err(e) if tuning.priority => {
                self.refuse_fast(&mut body, &e);
                self.post(&body).await?
            }
            r => r?,
        };
        self.log_usage(&reply["usage"]);
        extract_text(&reply)
    }

    async fn complete_streaming(
        &self,
        request: &StepRequest,
        on_text: &mut (dyn for<'s> FnMut(&'s str) + Send),
    ) -> Result<String> {
        let (mut body, tuning) = self.body(request);
        body["stream"] = true.into();
        let mut reply = stream::Reply::default();
        match self.post_stream(&body, &mut reply, on_text).await {
            // As in `complete`, but only if nothing was handed out yet.
            Err(e) if tuning.priority && reply.text.is_empty() => {
                self.refuse_fast(&mut body, &e);
                reply = stream::Reply::default();
                self.post_stream(&body, &mut reply, on_text).await?;
            }
            r => r?,
        }
        self.log_usage(&reply.usage);
        reply.finish()
    }
}
