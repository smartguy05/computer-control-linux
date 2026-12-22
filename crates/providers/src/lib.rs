//! cc-providers: LLM clients implementing [`cc_core::traits::ChatModel`] and
//! [`cc_core::traits::RealtimeModel`].
//!
//! | Provider   | Chat (planning steps)         | Live voice              |
//! |------------|-------------------------------|-------------------------|
//! | Anthropic  | Messages API                  | — (use pipeline voice)  |
//! | OpenAI     | Chat Completions (+ compatible servers) | Realtime API (WebSocket) |
//! | Gemini     | generateContent               | Live API (WebSocket)    |
//! | Demo       | canned offline replies        | —                       |

pub mod anthropic;
pub mod catalog;
pub mod demo;
pub mod gemini;
pub mod github;
pub mod http;
pub mod image;
pub mod openai;
pub mod realtime;
mod sse;

use cc_core::config::{LiveProvider, ModelConfig, ProviderKind, VoiceConfig};
use cc_core::traits::{ChatModel, RealtimeModel};
use cc_core::{CoreError, Result};
use std::sync::Arc;

/// Build the chat model selected in config. `api_key` is required except for `demo`.
pub fn chat_model(config: &ModelConfig, api_key: Option<String>) -> Result<Arc<dyn ChatModel>> {
    let need_key = || {
        api_key.clone().filter(|k| !k.is_empty()).ok_or_else(|| {
            CoreError::Config(format!(
                "no API key for {0}: run `{2}` or set {1}",
                config.provider.key_name(),
                config.provider.env_var(),
                cc_core::app::current().command(&format!("key set {}", config.provider.key_name()))
            ))
        })
    };
    let model = config.model_id().to_string();
    let endpoint = (!config.endpoint.is_empty()).then(|| config.endpoint.clone());
    let tuning = config.tuning();
    Ok(match config.provider {
        ProviderKind::Demo => Arc::new(demo::DemoModel),
        ProviderKind::Anthropic => {
            Arc::new(anthropic::Anthropic::new(need_key()?, model, endpoint).with_tuning(tuning))
        }
        // Local OpenAI-compatible servers often need no key.
        ProviderKind::OpenAi => {
            let key = if endpoint.is_some() {
                api_key.unwrap_or_default()
            } else {
                need_key()?
            };
            Arc::new(openai::OpenAi::new(key, model, endpoint).with_tuning(tuning))
        }
        ProviderKind::Gemini => {
            Arc::new(gemini::Gemini::new(need_key()?, model, endpoint).with_tuning(tuning))
        }
    })
}

/// Build the live voice model selected in config.
pub fn realtime_model(voice: &VoiceConfig, api_key: String) -> Arc<dyn RealtimeModel> {
    let model = (!voice.live_model.is_empty()).then(|| voice.live_model.clone());
    match voice.live_provider {
        LiveProvider::OpenAi => Arc::new(realtime::openai::OpenAiRealtime::new(api_key, model)),
        LiveProvider::Gemini => Arc::new(realtime::gemini::GeminiLive::new(api_key, model)),
    }
}

/// Install the process-wide TLS crypto provider. Call once at startup, before any
/// live (WebSocket) connection: two rustls backends are linked, so rustls cannot pick one.
pub fn init_tls() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}
