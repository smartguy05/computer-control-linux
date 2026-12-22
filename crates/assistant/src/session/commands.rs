//! The session's command loop: [`UiCommand`]s from the panel, tray and overlay,
//! and [`Request`]s from the binary's IPC and global shortcuts.

use super::{Request, Shell};
use crate::background::Hub;
use crate::confirm::UiConfirmer;
use crate::schedule::Reminders;
use crate::voice::Voice;
use crate::{Parts, UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::{Config, VoiceMode};
use cc_core::session::{Confirmer, Decision};
use cc_core::workers::Coordinator;
use std::sync::Arc;
use tokio::sync::mpsc;

/// What the loop acts on.
pub(super) struct Loop {
    pub cfg: Config,
    pub parts: Parts,
    pub shell: Shell,
    pub ui: async_channel::Sender<UiEvent>,
    pub cmd_tx: mpsc::UnboundedSender<UiCommand>,
    pub events_tx: mpsc::UnboundedSender<AgentEvent>,
    pub confirmer: Arc<UiConfirmer>,
    /// What every agent asks (the cards, or a voice confirmer around them).
    pub asker: Arc<dyn Confirmer>,
    pub coordinator: Arc<Coordinator>,
    pub voice: Arc<Voice>,
    pub hub: Option<Arc<Hub>>,
    pub reminders: Option<Arc<Reminders>>,
    pub reporter: Option<Arc<crate::report::Reporter>>,
}

impl Loop {
    /// Carry out commands until [`UiCommand::Quit`] (or both channels close).
    pub async fn run(
        self,
        mut cmd_rx: mpsc::UnboundedReceiver<UiCommand>,
        mut req_rx: mpsc::UnboundedReceiver<Request>,
    ) {
        let Loop {
            cfg,
            parts,
            shell,
            ui,
            cmd_tx,
            events_tx,
            confirmer,
            asker,
            coordinator,
            voice,
            hub,
            reminders,
            reporter,
        } = self;
        loop {
            let command = tokio::select! {
                Some(c) = cmd_rx.recv() => c,
                Some(r) = req_rx.recv() => match r {
                    Request::Toggle => { let _ = ui.send(UiEvent::Toggle).await; continue; }
                    Request::TalkKey => {
                        talk_key(&cfg, &shell, &ui, &cmd_tx).await;
                        continue;
                    }
                    Request::Command(c) => c,
                },
                else => break,
            };
            match command {
                UiCommand::Submit(text) => {
                    let _ = ui.send(UiEvent::UserSaid(text.clone())).await;
                    coordinator.submit(&text);
                }
                UiCommand::ToggleVoice => voice.toggle(
                    coordinator.clone(),
                    parts.clone(),
                    asker.clone(),
                    events_tx.clone(),
                ),
                UiCommand::StopAll => {
                    coordinator.cancel_all();
                    confirmer.stop_all();
                    voice.stop();
                    // After the stop has cleared the speaker; once per stop.
                    voice.stop_key_cue();
                    let _ = ui.send(UiEvent::Notice("Stopped.".into())).await;
                }
                UiCommand::Confirm { id, decision } => confirmer.answer(id, decision),
                UiCommand::Card { id, button } if crate::report::owns_card(id) => {
                    if let Some(r) = &reporter {
                        r.card(id, &button);
                    }
                }
                UiCommand::Card { id, button } if Reminders::owns(id) => {
                    if let Some(r) = reminders.clone() {
                        tokio::spawn(async move { r.card(id, &button).await });
                    }
                }
                UiCommand::Card { id, button } => match &hub {
                    Some(hub) if Hub::is_handoff(id) => {
                        let hub = hub.clone();
                        tokio::spawn(async move { hub.card(id, &button).await });
                    }
                    Some(hub) if button == "peek" => hub.peek().await,
                    // A background task's approval card.
                    _ => confirmer.answer(
                        id,
                        match button.as_str() {
                            "approve" | "run" => Decision::Run,
                            "skip" => Decision::Skip,
                            _ => Decision::Stop,
                        },
                    ),
                },
                UiCommand::PeekBackground => match &hub {
                    Some(hub) => hub.peek().await,
                    None => {
                        let _ = ui
                            .send(UiEvent::Notice(
                                "Background tasks are off: they need screen_context and allow_actions."
                                    .into(),
                            ))
                            .await;
                    }
                },
                UiCommand::StopBackground => {
                    coordinator.cancel_background();
                    confirmer.stop_background();
                    let _ = ui
                        .send(UiEvent::Notice("Stopped the background task.".into()))
                        .await;
                }
                UiCommand::Privacy {
                    app,
                    action,
                    seconds,
                } => {
                    if let Some(note) =
                        crate::privacy::apply(&parts.privacy, &app, &action, seconds)
                    {
                        let _ = ui.send(UiEvent::Notice(note)).await;
                    }
                    let _ = ui
                        .send(UiEvent::Privacy(crate::privacy::snapshot(&parts.privacy)))
                        .await;
                }
                UiCommand::ShowPanel => {
                    let _ = ui.send(UiEvent::Show).await;
                }
                UiCommand::Settings | UiCommand::Restart => {
                    todo!("settings: the session's Settings and Restart commands")
                }
                UiCommand::Quit => {
                    coordinator.cancel_all();
                    coordinator.cancel_background();
                    if let Some(hub) = &hub {
                        hub.back.life.stop().await;
                    }
                    voice.shutdown();
                    ui.close();
                    break;
                }
            }
        }
    }
}

/// The talk shortcut: listen when voice is on (showing the panel first when
/// there is no overlay); otherwise open the overlay's text box, or show or
/// hide the panel without one.
async fn talk_key(
    cfg: &Config,
    shell: &Shell,
    ui: &async_channel::Sender<UiEvent>,
    cmds: &mpsc::UnboundedSender<UiCommand>,
) {
    let voice_on = cfg.voice.mode != VoiceMode::Off;
    if voice_on {
        if shell.overlay.is_none() {
            let _ = ui.send(UiEvent::Show).await;
        }
        let _ = cmds.send(UiCommand::ToggleVoice);
    } else if let Some(o) = &shell.overlay {
        // In a task of its own: an overlay that stops answering must not hold
        // up Stop, Confirm or Quit behind it.
        let o = o.clone();
        tokio::spawn(async move {
            let _ = o.show_entry().await;
        });
    } else {
        let _ = ui.send(UiEvent::Toggle).await;
    }
}
