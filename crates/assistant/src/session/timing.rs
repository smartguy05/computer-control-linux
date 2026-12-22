//! The session's half of the turn timing line (`cc_assistant::timing`): the
//! foreground assistant's events stamp the voice's clock, and each turn's
//! `turn timing:` line is logged once its reply has started to play (or
//! nothing is going to play). Also what the voice warms when he starts talking.

use crate::confirm::UiConfirmer;
use crate::timing::TurnClock;
use crate::voice::{Voice, stt};
use cc_core::AgentEvent;
use cc_core::config::{Config, ProviderKind};
use cc_core::traits::ChatModel;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Longest a finished turn's line waits for its reply's first audio.
const AUDIO_WAIT: Duration = Duration::from_secs(10);

/// Give the confirmer the voice's clock (each step's split) and warm the
/// model's and speech to text's hosts when he starts talking. Nothing of his
/// is sent: a bare request to each host (`cc_providers::http::warm`).
pub(super) fn wire(
    cfg: &Config,
    cards: &UiConfirmer,
    voice: &Arc<Voice>,
    model: Arc<dyn ChatModel>,
    has_openai_key: bool,
) {
    cards.with_turn_clock(voice.clock().clone());
    let cloud_ears = stt::plan(cfg, has_openai_key).contains(&stt::Ear::OpenAi);
    let ears = cloud_ears.then(|| {
        format!(
            "{}/audio/transcriptions",
            cc_providers::openai::DEFAULT_BASE
        )
    });
    voice.on_warm(Arc::new(move || {
        let (model, ears) = (model.clone(), ears.clone());
        tokio::spawn(async move {
            let hear = async {
                if let Some(url) = &ears {
                    cc_providers::http::warm(url).await;
                }
            };
            tokio::join!(model.warm(), hear);
        });
    }));
}

/// Whether the OpenAI key is there (the cloud speech to text needs it).
pub(super) fn has_openai_key(secrets: &dyn crate::secrets::Secrets) -> bool {
    secrets.get(ProviderKind::OpenAi).is_some()
}

/// Stamp the clock from one agent event; the foreground assistant only.
pub(super) fn on_event(voice: &Arc<Voice>, event: &AgentEvent) {
    let clock = voice.clock();
    match event {
        AgentEvent::Started { worker: 0, .. } => clock.started(Instant::now()),
        AgentEvent::ReplyDelta { worker: 0, .. } => clock.first_token(Instant::now()),
        AgentEvent::Finished { worker: 0 } => {
            clock.ended(Instant::now());
            tokio::spawn(log_when_heard(clock.clone(), voice.clone()));
        }
        _ => {}
    }
}

/// Log the finished turn's line once its first audio played, once nothing is
/// playing or about to, or after [`AUDIO_WAIT`].
async fn log_when_heard(clock: TurnClock, voice: Arc<Voice>) {
    let ended = Instant::now();
    // The reply is handed to the voice just after the turn's end.
    let settle = Duration::from_millis(300);
    while clock.awaiting_audio() && ended.elapsed() < AUDIO_WAIT {
        let quiet = !voice.replies_spoken() || !voice.is_busy();
        if quiet && ended.elapsed() >= settle {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    for timing in clock.close() {
        tracing::info!("{}", timing.line());
    }
}
