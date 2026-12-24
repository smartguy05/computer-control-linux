//! The session's command loop: [`UiCommand`]s from the panel, tray and overlay,
//! and [`Request`]s from the binary's IPC and global shortcuts.

use super::{Channels, Ended, Request, Shell};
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
    /// [`UiCommand::Restart`] ends the loop (`run_restartable`).
    pub restartable: bool,
    /// The session's long-lived tasks, ended on a restart.
    pub tasks: Vec<tokio::task::AbortHandle>,
}

/// Said after Stop while a task goes on that the assistant took to the
/// background by itself.
pub const STILL_RUNNING: &str =
    "Your background task is still running. To end it, say: stop the background task.";
/// Said when the assistant restarts for new settings.
pub const RESTARTING: &str = "Restarting with the new settings.";
/// Said when the settings are asked for while the model works on the desktop
/// (it could have clicked the panel's button or the tray's item itself).
pub const SETTINGS_BUSY: &str = "The settings open once the assistant has finished what it is \
     doing. Press Stop to end it now, then open the settings again.";
/// Said when a session that cannot restart gets new settings.
pub const NEXT_START: &str = "The new settings apply the next time the assistant starts.";

impl Loop {
    /// Carry out commands until [`UiCommand::Quit`] (or both channels close),
    /// or a [`UiCommand::Restart`] when restartable.
    pub async fn run(
        self,
        mut cmd_rx: mpsc::UnboundedReceiver<UiCommand>,
        mut req_rx: mpsc::UnboundedReceiver<Request>,
    ) -> Ended {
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
            restartable,
            tasks,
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
                UiCommand::StopAll | UiCommand::StopFrom(_) => {
                    // Before the rest: what he is told of last is stopped too.
                    coordinator.stop_chosen(confirmer.background_waiting());
                    coordinator.cancel_all();
                    confirmer.stop_all();
                    voice.stop();
                    // After the stop has cleared the speaker; once per stop.
                    voice.stop_key_cue();
                    let _ = ui.send(UiEvent::Notice("Stopped.".into())).await;
                    // One he never asked to have out of sight goes on there.
                    if coordinator.has_chosen() {
                        let _ = ui.send(UiEvent::Notice(STILL_RUNNING.into())).await;
                        let voice = voice.clone();
                        tokio::spawn(async move { voice.speak(STILL_RUNNING).await });
                    }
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
                // Only the user's own click, tray item or command opens it:
                // while the model works on the desktop the click could be
                // its own, so not then (a step waiting for the user's answer
                // has the model stopped: that click is the user's).
                UiCommand::Settings
                    if coordinator.foreground_running() && !confirmer.foreground_waiting() =>
                {
                    let _ = ui.send(UiEvent::Notice(SETTINGS_BUSY.into())).await;
                }
                UiCommand::Settings => {
                    let _ = ui.send(UiEvent::Settings).await;
                }
                UiCommand::Restart if !restartable => {
                    let _ = ui.send(UiEvent::Notice(NEXT_START.into())).await;
                }
                UiCommand::Restart => {
                    // Every turn stops; a waiting step is answered Stop: never run.
                    coordinator.cancel_all();
                    coordinator.cancel_background();
                    confirmer.stop_all();
                    confirmer.stop_background();
                    if let Some(hub) = &hub {
                        hub.back.life.stop().await;
                    }
                    voice.shutdown();
                    let _ = ui.send(UiEvent::Notice(RESTARTING.into())).await;
                    // Let go of what would keep this session alive beside the next.
                    coordinator.set_interceptor(Arc::new(|_: &str| false));
                    end(tasks);
                    return Ended::Restart(Channels {
                        ui,
                        commands: cmd_tx,
                        command_rx: cmd_rx,
                        requests: req_rx,
                    });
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
        Ended::Quit
    }
}

/// End the session's long-lived tasks; the event fan-out a moment later, so
/// the stopped turns' last events still reach the panel.
fn end(tasks: Vec<tokio::task::AbortHandle>) {
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        for t in tasks {
            t.abort();
        }
    });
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
