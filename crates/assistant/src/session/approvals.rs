//! Which confirmer the session's agents ask (`control.approve_by`, SPEC §4):
//! the card as before, or an `approve::VoiceConfirmer` around it.
//!
//! - `card` (the default): the [`UiConfirmer`] itself; no voice confirmer is built.
//! - `voice` / `both`: a `VoiceConfirmer` over the session's voice (or
//!   `Parts::hearing` in tests), sharing the voice's floor with the hands-free
//!   loop and the interceptor. A spoken "stop" sends `UiCommand::StopFrom`, the
//!   Stop key's path. With `voice` and the voice off, the user is told every
//!   step will be skipped (`approve::VOICE_OFF_NOTICE`).
//! - In a live voice session: the card, with no countdown on any review card
//!   (risky steps never run on their own), and the user is told why
//!   (`approve::LIVE_NOTICE`). The live agent (`voice.toggle`) asks the same.

use crate::approve::{self, Rules, VoiceConfirmer, VoiceHearing, Wanted};
use crate::confirm::UiConfirmer;
use crate::voice::Voice;
use crate::{Parts, StopSource, UiCommand, UiEvent};
use cc_core::config::Config;
use cc_core::session::Confirmer;
use std::sync::Arc;
use tokio::sync::mpsc;

/// The session's cards. Spoken approvals asked for in a live session wait on
/// the card instead, so no review there counts down.
pub(super) fn cards(cfg: &Config, ui: &async_channel::Sender<UiEvent>) -> UiConfirmer {
    match approve::wanted(cfg) {
        Wanted::CardInLive => UiConfirmer::without_countdown(ui.clone()),
        _ => UiConfirmer::new(ui.clone(), cfg.control.review_seconds),
    }
}

/// The confirmer for every agent in the session.
pub(super) fn confirmer(
    cfg: &Config,
    parts: &Parts,
    cards: &Arc<UiConfirmer>,
    voice: &Arc<Voice>,
    told: &approve::Told,
    ui: &async_channel::Sender<UiEvent>,
    cmds: &mpsc::UnboundedSender<UiCommand>,
) -> Arc<dyn Confirmer> {
    // Only the real voice can be off; a test's hearing is always there.
    let heard = parts.hearing.is_some();
    let notice =
        approve::startup_notice(cfg).filter(|n| !(heard && *n == approve::VOICE_OFF_NOTICE));
    if let Some(notice) = notice {
        tracing::warn!("control.approve_by: {notice}");
        let _ = ui.try_send(UiEvent::Notice(notice.into()));
        let voice = voice.clone();
        tokio::spawn(async move { voice.ask_aloud(notice).await });
    }
    match approve::wanted(cfg) {
        Wanted::Card | Wanted::CardInLive => cards.clone(),
        Wanted::Voice(by) => {
            tracing::info!("spoken approvals: {by:?}");
            let hearing = parts
                .hearing
                .clone()
                .unwrap_or_else(|| Arc::new(VoiceHearing::new(voice.clone())));
            let rules = Rules {
                wake: voice.wake_phrase().map(str::to_string),
                ..Rules::from_config(&cfg.control)
            };
            let confirmer = Arc::new(VoiceConfirmer::new(
                cards.clone(),
                ui.clone(),
                hearing,
                by,
                rules,
                voice.floor(),
            ));
            confirmer.after(told.clone());
            let cmds = cmds.clone();
            confirmer.on_stop(Arc::new(move || {
                let _ = cmds.send(UiCommand::StopFrom(StopSource::Voice));
            }));
            confirmer
        }
    }
}
