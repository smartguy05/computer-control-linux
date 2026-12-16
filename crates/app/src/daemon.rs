//! The long-running assistant: GTK on the main thread, everything else on Tokio.
//!
//! ```text
//!  tray / panel / IPC / hotkey ──UiCommand──► command loop ──► Coordinator ──AgentEvent──► fan-out ──► panel, TTS
//!                                                   └──► Voice (listen once / live session)
//! ```

use crate::confirm::UiConfirmer;
use crate::ipc::{self, Request};
use crate::overlay;
use crate::voice::Voice;
use crate::wiring::Parts;
use cc_core::AgentEvent;
use cc_core::config::{Config, VoiceMode};
use cc_core::session::Confirmer;
use cc_core::workers::{AgentFactory, Coordinator};
use cc_desktop::shell::overlay::Overlay;
use cc_ui::{UiCommand, UiEvent};
use std::sync::Arc;
use tokio::sync::mpsc;

pub fn run(cfg: Config, show: bool) -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    // Everything sends UI events to `ui_tx`; the overlay bridge forwards them to the
    // GNOME Shell overlay (if installed) and the GTK panel.
    let (ui_tx, bridge_rx) = async_channel::unbounded::<UiEvent>();
    let (panel_tx, ui_rx) = async_channel::unbounded::<UiEvent>();
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<UiCommand>();
    let (req_tx, req_rx) = mpsc::unbounded_channel::<Request>();
    rt.block_on(ipc::serve(req_tx))?;
    let overlay = rt.block_on(async {
        tokio::time::timeout(std::time::Duration::from_millis(1500), Overlay::connect())
            .await
            .ok()
            .flatten()
    });
    let active: overlay::Active = Arc::default();
    rt.spawn(overlay::run(
        overlay.clone(),
        active.clone(),
        bridge_rx,
        panel_tx,
        cmd_tx.clone(),
    ));
    // With the overlay, the panel is an optional history window (tray › Show).
    let show = show && overlay.is_none();
    let parts = Parts::new(&cfg)?;
    tracing::info!("model: {}", parts.model.name());
    {
        let (ui, cmds) = (ui_tx.clone(), cmd_tx.clone());
        rt.spawn(async move {
            if let Err(e) = background(cfg, parts, overlay, ui.clone(), cmds, cmd_rx, req_rx).await
            {
                tracing::error!("{e:#}");
                let _ = ui.send(UiEvent::Notice(format!("{e:#}"))).await;
            }
        });
    }
    let _ = cc_ui::run(ui_rx, cmd_tx, show);
    let _ = std::fs::remove_file(ipc::socket_path());
    rt.shutdown_timeout(std::time::Duration::from_secs(1));
    Ok(())
}

async fn background(
    cfg: Config,
    parts: Parts,
    overlay: Option<Overlay>,
    ui: async_channel::Sender<UiEvent>,
    cmd_tx: mpsc::UnboundedSender<UiCommand>,
    mut cmd_rx: mpsc::UnboundedReceiver<UiCommand>,
    mut req_rx: mpsc::UnboundedReceiver<Request>,
) -> anyhow::Result<()> {
    if cfg.ui.tray {
        cc_ui::tray::spawn(cmd_tx.clone()).await;
    }
    let confirmer = Arc::new(UiConfirmer::new(ui.clone(), cfg.control.review_seconds));
    let (events_tx, mut events_rx) = mpsc::unbounded_channel::<AgentEvent>();
    let factory: AgentFactory = {
        let (parts, confirmer) = (parts.clone(), confirmer.clone());
        Arc::new(move || parts.agent(confirmer.clone() as Arc<dyn Confirmer>))
    };
    let coordinator = Arc::new(Coordinator::new(factory, events_tx.clone()));
    let voice = Voice::new(&cfg, ui.clone());
    voice.start_hands_free(coordinator.clone());
    // Start the screen stream now (silent once approved), so frames are ready by the
    // first request and screenshots never need the flashing portal.
    if cfg.control.screen_context
        && let Some(desktop) = parts.desktop.clone()
    {
        tokio::spawn(async move {
            if let Err(e) = desktop.warm_up().await {
                tracing::info!("screen stream not started yet: {e}");
            }
        });
    }

    // Fan agent events out to the panel and the speaker.
    {
        let (ui, voice) = (ui.clone(), voice.clone());
        tokio::spawn(async move {
            while let Some(event) = events_rx.recv().await {
                if let AgentEvent::Reply { text, .. } = &event {
                    let (voice, text) = (voice.clone(), text.clone());
                    tokio::spawn(async move { voice.speak(&text).await });
                }
                if ui.send(UiEvent::Agent(event)).await.is_err() {
                    break;
                }
            }
        });
    }

    // Global shortcut (GNOME 48+); falls back to `cclinux toggle` bound in GNOME settings.
    {
        let (cmds, ui, hotkey, voice_on, overlay) = (
            cmd_tx.clone(),
            ui.clone(),
            cfg.ui.hotkey.clone(),
            cfg.voice.mode != VoiceMode::Off,
            overlay.clone(),
        );
        tokio::spawn(async move {
            match cc_desktop::portal::global_shortcuts::listen(&hotkey).await {
                Ok(mut rx) => {
                    while let Some(id) = rx.recv().await {
                        if id == cc_desktop::portal::global_shortcuts::STOP {
                            let _ = cmds.send(UiCommand::StopAll);
                        } else if voice_on {
                            if overlay.is_none() {
                                let _ = ui.send(UiEvent::Show).await;
                            }
                            let _ = cmds.send(UiCommand::ToggleVoice);
                        } else if let Some(o) = &overlay {
                            crate::overlay::show_entry(o).await;
                        } else {
                            let _ = ui.send(UiEvent::Toggle).await;
                        }
                    }
                }
                Err(e) => tracing::info!(
                    "global shortcut unavailable ({e}); bind `cclinux toggle` in GNOME Settings › Keyboard"
                ),
            }
        });
    }

    loop {
        let command = tokio::select! {
            Some(c) = cmd_rx.recv() => c,
            Some(r) = req_rx.recv() => match r {
                Request::Toggle => { let _ = ui.send(UiEvent::Toggle).await; continue; }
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
                confirmer.clone() as Arc<dyn Confirmer>,
                events_tx.clone(),
            ),
            UiCommand::StopAll => {
                coordinator.cancel_all();
                confirmer.stop_all();
                voice.stop();
                let _ = ui.send(UiEvent::Notice("Stopped.".into())).await;
            }
            UiCommand::Confirm { id, decision } => confirmer.answer(id, decision),
            UiCommand::ShowPanel => {
                let _ = ui.send(UiEvent::Show).await;
            }
            UiCommand::Quit => {
                coordinator.cancel_all();
                voice.shutdown();
                ui.close();
                break;
            }
        }
    }
    Ok(())
}
