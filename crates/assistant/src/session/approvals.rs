//! Which confirmer the session's agents ask (`control.approve_by`, SPEC §4):
//! the card as before, or an `approve::VoiceConfirmer` around it.
//!
//! - `card` (the default): the [`UiConfirmer`] itself; no voice confirmer is built.
//! - `voice` / `both`: a `VoiceConfirmer` over the session's voice (or
//!   `Parts::hearing` in tests), sharing the voice's floor with the hands-free
//!   loop and the interceptor. A spoken "stop" sends `UiCommand::StopAll`, the
//!   Stop key's path.
//! - In a live voice session: the card, and the user is told why
//!   (`approve::LIVE_NOTICE`).

use crate::approve::{self, Rules, VoiceConfirmer, VoiceHearing, Wanted};
use crate::confirm::UiConfirmer;
use crate::voice::Voice;
use crate::{Parts, UiCommand, UiEvent};
use cc_core::config::Config;
use cc_core::session::Confirmer;
use std::sync::Arc;
use tokio::sync::mpsc;

/// The confirmer for every agent in the session.
pub(super) fn confirmer(
    cfg: &Config,
    parts: &Parts,
    cards: &Arc<UiConfirmer>,
    voice: &Arc<Voice>,
    ui: &async_channel::Sender<UiEvent>,
    cmds: &mpsc::UnboundedSender<UiCommand>,
) -> Arc<dyn Confirmer> {
    match approve::wanted(cfg) {
        Wanted::Card => cards.clone(),
        Wanted::CardInLive => {
            tracing::warn!("control.approve_by: {}", approve::LIVE_NOTICE);
            let _ = ui.try_send(UiEvent::Notice(approve::LIVE_NOTICE.into()));
            let voice = voice.clone();
            tokio::spawn(async move { voice.ask_aloud(approve::LIVE_NOTICE).await });
            cards.clone()
        }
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
            let cmds = cmds.clone();
            confirmer.on_stop(Arc::new(move || {
                let _ = cmds.send(UiCommand::StopAll);
            }));
            confirmer
        }
    }
}
