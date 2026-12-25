//! The session's part in telling him when a download is done
//! (`crate::transfers`): what tells him, and when.

use super::Shell;
use super::retry::Offer;
use crate::approve::Told;
use crate::confirm::UiConfirmer;
use crate::transfers::{Quiet, Transfers, Ways};
use crate::voice::Voice;
use crate::{Parts, UiEvent};
use cc_core::config::Config;
use cc_core::workers::Coordinator;
use std::sync::Arc;

/// What hears of downloads and copies, where the binary has a watcher.
pub(super) fn transfers(
    cfg: &Config,
    parts: &Parts,
    shell: &Shell,
    voice: &Arc<Voice>,
    ui: &async_channel::Sender<UiEvent>,
    told: &Told,
    quiet: Quiet,
) -> Option<Arc<Transfers>> {
    let ways = Ways {
        voice: voice.clone(),
        ui: ui.clone(),
        launcher: parts.platform.launcher.clone(),
        notifier: shell.notifier.clone(),
        told: told.clone(),
        quiet,
    };
    let host = parts.transfers.clone()?;
    Some(Transfers::new(
        host,
        &cfg.background,
        ways,
        parts.waits.clone(),
    ))
}

/// Whether nothing of his runs, is asked, or was asked a moment ago: a line
/// about something else may be said.
pub(super) fn quiet(
    coordinator: &Arc<Coordinator>,
    cards: &Arc<UiConfirmer>,
    voice: &Arc<Voice>,
    offer: &Arc<Offer>,
) -> Quiet {
    let (c, cards) = (Arc::downgrade(coordinator), Arc::downgrade(cards));
    let (v, offer) = (Arc::downgrade(voice), offer.clone());
    Arc::new(move || {
        let (Some(c), Some(cards), Some(v)) = (c.upgrade(), cards.upgrade(), v.upgrade()) else {
            return false;
        };
        let asking =
            cards.foreground_waiting() || cards.background_waiting() || v.floor().is_asking();
        // Our question at a turn's end: while it is said, and while he may answer.
        let asked = c.asks_him() && v.may_be_answered();
        !(c.foreground_pending() || asking || asked || offer.is_open())
    })
}
