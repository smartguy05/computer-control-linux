//! The long-running assistant: GTK on the main thread, everything else on Tokio.
//!
//! ```text
//!  tray / panel / IPC / hotkey ──UiCommand──► command loop ──► Coordinator ──AgentEvent──► fan-out ──► panel, TTS
//!                                                   └──► Voice (listen once / live session)
//! ```

use crate::ipc::{self, Request};
use crate::overlay;
use cc_assistant::Parts;
use cc_assistant::background::{Hub, Intercepted};
use cc_assistant::confirm::UiConfirmer;
use cc_assistant::memory::{Learner, TurnLog};
use cc_assistant::schedule::Reminders;
use cc_assistant::voice::Voice;
use cc_core::AgentEvent;
use cc_core::config::{Config, VoiceMode};
use cc_core::session::{Confirmer, Decision};
use cc_core::workers::{AgentFactory, Coordinator};
use cc_desktop::shell::overlay::Overlay;
use cc_ui::{UiCommand, UiEvent};
use std::sync::Arc;
use tokio::sync::mpsc;

/// How long to wait at startup for an installed overlay extension.
const OVERLAY_WAIT_SECS: u64 = 10;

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
    // Before any portal request (GlobalShortcuts needs an app id). At login the portal
    // may still be starting; the login scope gives the id then anyway.
    rt.block_on(async {
        let wait = std::time::Duration::from_secs(5);
        if tokio::time::timeout(wait, cc_desktop::portal::register_app())
            .await
            .is_err()
        {
            tracing::info!("portals: app id registration timed out");
        }
    });
    // At login we start in the same second as the shell, before it has loaded its
    // extensions, so an installed overlay is given time to appear.
    let wait = std::time::Duration::from_secs(if Overlay::installed() {
        OVERLAY_WAIT_SECS
    } else {
        0
    });
    let overlay = rt.block_on(async {
        let patience = wait + std::time::Duration::from_millis(1500);
        tokio::time::timeout(patience, Overlay::connect_within(wait))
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
    let parts = Parts::new(&cfg, crate::host::build(&cfg)?)?;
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
        // Not awaited: at login the tray host may take a while to appear.
        tokio::spawn(cc_ui::tray::spawn(cmd_tx.clone()));
    }
    let confirmer = Arc::new(UiConfirmer::new(ui.clone(), cfg.control.review_seconds));
    let (events_tx, mut events_rx) = mpsc::unbounded_channel::<AgentEvent>();
    let factory: AgentFactory = {
        let (parts, confirmer) = (parts.clone(), confirmer.clone());
        Arc::new(move || parts.agent(confirmer.clone() as Arc<dyn Confirmer>))
    };
    // Background tasks run on the back desk, a hidden desktop of their own.
    let cards = overlay
        .as_ref()
        .is_some_and(|o| o.version >= cc_desktop::shell::overlay::CARDS_VERSION);
    // Without overlay cards, hand-offs and reminders become notifications.
    let notifier =
        (!cards).then(|| Arc::new(crate::notify::NotifySend) as Arc<dyn cc_assistant::Notifier>);
    let hub = parts.back.clone().map(|back| {
        Hub::new(
            back,
            parts.platform.launcher.clone(),
            notifier.clone(),
            ui.clone(),
            cc_tools::output_dir(&cfg.ui.output_dir),
            cards,
        )
    });
    let background_factory: Option<AgentFactory> = hub.clone().map(|hub| {
        let (parts, confirmer) = (parts.clone(), confirmer.clone());
        Arc::new(move || {
            parts
                .background_agent(confirmer.clone() as Arc<dyn Confirmer>, hub.sink())
                .expect("the back desk exists when the hub does")
        }) as AgentFactory
    });
    let coordinator = Arc::new(Coordinator::with_background(
        factory,
        background_factory,
        events_tx.clone(),
    ));
    let voice = Voice::new(&cfg, ui.clone(), parts.secrets.clone());
    let reminders = parts.schedule.clone().map(|schedule| {
        Reminders::new(
            schedule,
            cfg.schedule.clone(),
            ui.clone(),
            voice.clone(),
            coordinator.clone(),
            hub.clone(),
            notifier.clone(),
        )
    });
    if let Some(hub) = &hub {
        tracing::info!("background tasks run on the back desk");
        hub.attach(&coordinator);
        hub.back.life.reap_leftovers().await;
        hub.back.life.watch_idle();
    }
    {
        let (weak, cmds, confirm) = (
            hub.as_ref().map(Arc::downgrade),
            cmd_tx.clone(),
            confirmer.clone(),
        );
        // Weak: the reminders hold the coordinator, which holds this.
        let reminders = reminders.as_ref().map(Arc::downgrade);
        coordinator.set_interceptor(Arc::new(move |text: &str| {
            // "Snooze" / "done" answers the reminder just heard.
            if let Some(r) = reminders.as_ref().and_then(|r| r.upgrade())
                && r.intercept(text)
            {
                return true;
            }
            let Some(hub) = weak.as_ref().and_then(|w| w.upgrade()) else {
                return false;
            };
            // "Yes" / "no" answers the background step that asked aloud.
            if let Some(yes) = cc_assistant::background::approval(text)
                && let Some(id) = confirm.only_background_review()
            {
                let decision = if yes { Decision::Run } else { Decision::Skip };
                let _ = cmds.send(UiCommand::Confirm { id, decision });
                return true;
            }
            match hub.intercept(text) {
                Intercepted::ShowMe(id) => {
                    let _ = cmds.send(UiCommand::Card {
                        id,
                        button: "show".into(),
                    });
                    true
                }
                Intercepted::StopBackground => {
                    let _ = cmds.send(UiCommand::StopBackground);
                    true
                }
                Intercepted::No => false,
            }
        }));
    }
    voice.start_hands_free(coordinator.clone(), parts.model.clone());
    {
        let (voice, model) = (voice.clone(), parts.model.clone());
        tokio::spawn(async move { voice.greet(model).await });
    }
    // A background step waiting for approval is asked aloud as well as on its card,
    // so it can't sit unseen. Spoken as a reply, so a plain "yes" works right after.
    if hub.is_some() && cfg.background.announce {
        let voice = voice.clone();
        confirmer.on_background_review(Arc::new(move |action: &cc_core::Action| {
            let (voice, question) = (
                voice.clone(),
                cc_assistant::confirm::review_question(action),
            );
            tokio::spawn(async move { voice.speak(&question).await });
        }));
    }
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

    if let Some(r) = &reminders {
        r.start_runner();
    }
    // The pill's hidden-apps menu follows the policy.
    cc_assistant::privacy::watch(parts.privacy.clone(), ui.clone());
    let learner = parts.memory.clone().map(|memory| {
        // Load the search model now, so the first request does not wait for it.
        let m = memory.clone();
        tokio::task::spawn_blocking(move || m.warm_up());
        if let Some(problem) = memory.take_problem() {
            let _ = ui.try_send(UiEvent::Notice(problem));
        }
        let model =
            cc_assistant::memory::learning_model(&cfg, &parts.model, &crate::secrets::KeyStore);
        Arc::new(Learner::new(memory, model))
    });
    let learner = learner.filter(|_| cfg.memory.learn);
    if let Some(learner) = &learner {
        let (learner, ui, v) = (learner.clone(), ui.clone(), voice.clone());
        voice.on_live_speech(Arc::new(move |said: String| {
            tokio::spawn(learn(learner.clone(), ui.clone(), v.clone(), said, vec![]));
        }));
    }

    // Fan agent events out to the panel and the speaker.
    {
        let (ui, voice, hub, announce) = (
            ui.clone(),
            voice.clone(),
            hub.clone(),
            cfg.background.announce,
        );
        tokio::spawn(async move {
            let mut narrator = cc_assistant::narrate::Narrator::default();
            let mut turns = TurnLog::default();
            while let Some(event) = events_rx.recv().await {
                if let Some(hub) = &hub {
                    hub.on_event(&event).await;
                }
                let quiet = cc_core::workers::is_background(event.worker()) && !announce;
                if let Some(line) = cc_assistant::narrate::scheduled(&event) {
                    let voice = voice.clone();
                    tokio::spawn(async move { voice.speak(&line).await });
                }
                if let Some(turn) = turns.on_event(&event)
                    && let Some(learner) = &learner
                {
                    let (learner, ui, voice) = (learner.clone(), ui.clone(), voice.clone());
                    tokio::spawn(async move {
                        let (said, opened) = (turn.request.clone(), turn.opened.clone());
                        learn(learner.clone(), ui, voice, said, opened).await;
                        learner.note(&turn).await;
                    });
                }
                if let Some(line) = narrator.line(&event)
                    && !quiet
                {
                    let voice = voice.clone();
                    tokio::spawn(async move { voice.narrate(&line).await });
                }
                // A foreground answer is spoken as the model writes it; its `Reply`
                // then only ends that line.
                match &event {
                    AgentEvent::ReplyDelta { text, .. } => voice.reply_delta(text),
                    AgentEvent::ReplyAbandoned { .. } => voice.reply_abandoned(),
                    // However the turn ended, its line takes no more text.
                    AgentEvent::Finished { worker: 0 } => {
                        voice.end_stream();
                    }
                    _ => {}
                }
                if let AgentEvent::Reply { text, .. } = &event
                    && !quiet
                    && !voice.end_stream()
                {
                    let (voice, text) = (voice.clone(), text.clone());
                    // Only what the user is waiting for keeps the microphone open
                    // without a word; a background result must be spoken to do so.
                    let background = cc_core::workers::is_background(event.worker());
                    tokio::spawn(async move {
                        if background {
                            voice.speak(&text).await;
                        } else {
                            voice.finish(&text).await;
                        }
                    });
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
                    tracing::info!("global shortcut ready (talk: {hotkey})");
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
                    cc_assistant::privacy::apply(&parts.privacy, &app, &action, seconds)
                {
                    let _ = ui.send(UiEvent::Notice(note)).await;
                }
                let _ = ui
                    .send(UiEvent::Privacy(cc_assistant::privacy::snapshot(
                        &parts.privacy,
                    )))
                    .await;
            }
            UiCommand::ShowPanel => {
                let _ = ui.send(UiEvent::Show).await;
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
    Ok(())
}

/// Learn from something the user said, and tell them what was kept.
async fn learn(
    learner: Arc<Learner>,
    ui: async_channel::Sender<UiEvent>,
    voice: Arc<Voice>,
    said: String,
    opened: Vec<String>,
) {
    if let Some(learned) = learner.heard(&said, &opened).await {
        if !learned.detail.is_empty() {
            let _ = ui.send(UiEvent::Notice(learned.detail)).await;
        }
        // Like a reply, so "no, forget that" works right after.
        voice.speak(&learned.line).await;
    }
}
