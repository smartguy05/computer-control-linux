//! The engines a [`Voice`](super::Voice) is built with: the reply voices in
//! order and the turn check.

use super::engines;
use crate::secrets::Secrets;
use cc_audio::tts::Piper;
use cc_core::config::{Config, ProviderKind, TtsEngine, expand_home};
use cc_core::traits::{Judge, SpeechRate, TextToSpeech};
use cc_providers::openai::Decisions;
use cc_providers::realtime::openai::RealtimeTts;
use std::sync::Arc;

/// Reply voices in preference order ([`engines::plan`]): OpenAI (if chosen
/// and a key exists), piper, then the system voice (espeak-ng; OneCore on
/// Windows). Each follows the shared `rate`.
pub(crate) fn tts_engines(
    cfg: &Config,
    secrets: &dyn Secrets,
    rate: &SpeechRate,
) -> Vec<Box<dyn TextToSpeech>> {
    let key = secrets.get(ProviderKind::OpenAi);
    if cfg.voice.tts == TtsEngine::OpenAi && key.is_none() {
        tracing::warn!(
            "voice.tts = openai needs `{}`; using piper",
            cc_core::app::current().command("key set openai")
        );
    }
    engines::plan(cfg, key.is_some())
        .into_iter()
        .map(|engine| -> Box<dyn TextToSpeech> {
            match engine {
                engines::Engine::OpenAi => {
                    let voice =
                        (!cfg.voice.tts_voice.is_empty()).then(|| cfg.voice.tts_voice.clone());
                    Box::new(
                        RealtimeTts::new(
                            key.clone().unwrap_or_default(),
                            None,
                            voice,
                            &cfg.voice.tts_style,
                        )
                        .with_rate(rate.clone()),
                    )
                }
                engines::Engine::Piper => Box::new(Piper {
                    bin: cfg.voice.piper_bin.clone(),
                    voice: expand_home(&cfg.voice.piper_voice),
                    rate: rate.clone(),
                }),
                engines::Engine::System => cc_audio::tts::system_voice_at(rate),
            }
        })
        .collect()
}

/// The turn check, when it is on and an OpenAI key exists. `"if_key"` (the
/// eyes-free profile) is quietly off without a key; `true` warns.
pub(super) fn turn_judge(cfg: &Config, secrets: &dyn Secrets) -> Option<Arc<dyn Judge>> {
    use cc_core::config::TurnCheck;
    let key = secrets.get(ProviderKind::OpenAi);
    if !cfg.voice.turn_check.wanted(key.is_some()) {
        if cfg.voice.turn_check == TurnCheck::On {
            tracing::warn!(
                "voice.turn_check needs `{}`; pauses end commands",
                cc_core::app::current().command("key set openai")
            );
        }
        return None;
    }
    let model = ProviderKind::OpenAi.default_decision_model()?.to_string();
    Some(Arc::new(Decisions::new(key?, model, None)))
}
