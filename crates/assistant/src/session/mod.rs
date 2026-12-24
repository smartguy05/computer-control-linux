//! The running assistant, as every OS binary uses it: the Coordinator and its
//! agents, background tasks (the hub), reminders, voice and memory learning,
//! the spoken shortcuts ("yes" to a waiting background step, "show me", "stop
//! the background task"), the fan-out of agent events to the narrator, the turn
//! log, the voice and the UI, and the loop that carries out [`UiCommand`]s.
//!
//! The binary keeps what is its own: the Tokio runtime and the channels, the UI
//! toolkit's main loop, the tray, its IPC server and global shortcuts (which
//! send [`Request`]s), and connecting to its overlay ([`Shell`]). Then it calls
//! [`run`].

mod approvals;
mod commands;
mod events;
mod intercept;
pub(crate) mod retry;
mod timing;

use crate::background::Hub;
use crate::memory::Learner;
use crate::schedule::Reminders;
use crate::voice::Voice;
use crate::{Notifier, OverlayCaps, OverlaySink, Parts, UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::Config;
use cc_core::workers::{AgentFactory, Coordinator};
use std::sync::Arc;
use tokio::sync::mpsc;

/// What reaches the assistant from outside its own windows: the binary's IPC
/// (`<app> toggle|talk|stop|show|quit|ask …`) and its global shortcuts.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Show the panel, or hide it if it is focused (`<app> toggle`).
    Toggle,
    /// The talk shortcut was pressed: listen when voice is on; otherwise open
    /// the overlay's text box, or show or hide the panel without an overlay.
    TalkKey,
    /// Anything the panel could send too (`talk`, `stop`, `show`, `quit`,
    /// `ask …`, the stop shortcut).
    Command(UiCommand),
}

/// The binary's on-screen surfaces beyond the UI event channel.
#[derive(Clone, Default)]
pub struct Shell {
    /// The overlay, when one is connected (`cclinux`: the GNOME Shell
    /// extension over D-Bus). The talk shortcut opens its text box.
    pub overlay: Option<Arc<dyn OverlaySink>>,
    /// What that overlay can show. Without cards, hand-offs and reminders go
    /// to `notifier`.
    pub caps: OverlayCaps,
    /// Desktop notifications with buttons, used only when the overlay cannot
    /// show cards.
    pub notifier: Option<Arc<dyn Notifier>>,
}

/// The session's ends of the binary's channels.
pub struct Channels {
    /// Everything the user sees goes here (the binary forwards it to its
    /// overlay and panel). Closed when the session quits.
    pub ui: async_channel::Sender<UiEvent>,
    /// A sender into `command_rx`: spoken shortcuts become commands too.
    pub commands: mpsc::UnboundedSender<UiCommand>,
    /// Commands from the panel, tray and overlay.
    pub command_rx: mpsc::UnboundedReceiver<UiCommand>,
    /// Requests from IPC and global shortcuts.
    pub requests: mpsc::UnboundedReceiver<Request>,
}

/// How [`run_restartable`] ended.
pub enum Ended {
    /// [`UiCommand::Quit`] (or both command channels closed): the UI channel is closed.
    Quit,
    /// [`UiCommand::Restart`]: the turns were stopped and the session's parts
    /// let go; the channels come back, the UI channel still open, for the
    /// next session with the new settings.
    Restart(Channels),
}

/// [`run`], except that [`UiCommand::Restart`] ends it with
/// [`Ended::Restart`] and the channels, so the binary can load the new config,
/// build new parts and start again without its panel, tray or overlay noticing.
pub async fn run_restartable(cfg: Config, parts: Parts, shell: Shell, channels: Channels) -> Ended {
    session(cfg, parts, shell, channels, true).await
}

/// Run the assistant on `parts` until [`UiCommand::Quit`], which stops the
/// agents, the back desk and the voice and closes `channels.ui`. A
/// [`UiCommand::Restart`] only says the new settings wait for the next start.
pub async fn run(cfg: Config, parts: Parts, shell: Shell, channels: Channels) {
    session(cfg, parts, shell, channels, false).await;
}

async fn session(
    cfg: Config,
    mut parts: Parts,
    shell: Shell,
    channels: Channels,
    restartable: bool,
) -> Ended {
    let Channels {
        ui,
        commands: cmd_tx,
        command_rx: cmd_rx,
        requests: req_rx,
    } = channels;
    // A `profile` inside a table does nothing (`config::parse`): say so once.
    for w in &cfg.warnings {
        tracing::warn!("config: {w}");
    }
    let confirmer = Arc::new(approvals::cards(&cfg, &ui));
    // `voice.narrate_steps`: each unasked step waits for its announcement.
    let cues = cfg.voice.narrate_steps.then(|| {
        let cues = Arc::new(crate::narrate::cue::StepCues::default());
        confirmer.with_step_cues(cues.clone());
        cues
    });
    let voice = Voice::new(&cfg, ui.clone(), parts.secrets.clone());
    if let Some(sounds) = parts.sounds.clone() {
        voice.set_sounds(sounds);
    }
    // "Shorter answers" reaches every later request through it.
    voice.set_request_note(parts.note.clone());
    // `voice.adapt_pauses`: his pace (numbers only) is kept with the app's state.
    if cfg.voice.adapt_pauses
        && let Ok(dir) = cc_core::config::data_dir()
    {
        use cc_core::store_file::{Format, StoreFile};
        voice.keep_pace(StoreFile::new(dir.join("pace.json"), Format::Json));
    }
    // Without a back desk that can run the "background" would take his screen,
    // or end in an error: no choice then.
    let ready = parts.back.as_ref().is_some_and(|b| b.life.ready());
    let by_context = cfg.background.by_context && ready;
    parts.settings.by_context = by_context;
    // One `turn timing:` line per foreground turn; connections warmed early.
    let openai_key = timing::has_openai_key(parts.secrets.as_ref());
    timing::wire(&cfg, &confirmer, &voice, parts.model.clone(), openai_key);
    // `control.approve_by`: the card (as before), or a voice confirmer around it.
    let asker = approvals::confirmer(&cfg, &parts, &confirmer, &voice, &ui, &cmd_tx);
    let (events_tx, events_rx) = mpsc::unbounded_channel::<AgentEvent>();
    let factory: AgentFactory = {
        let (parts, asker) = (parts.clone(), asker.clone());
        Arc::new(move || parts.agent(asker.clone()))
    };
    // Background tasks run on the back desk, a hidden desktop of their own.
    let cards = shell.caps.cards;
    // Without overlay cards, hand-offs and reminders become notifications.
    let notifier = shell.notifier.clone().filter(|_| !cards);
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
        let (parts, asker) = (parts.clone(), asker.clone());
        Arc::new(move || {
            parts
                .background_agent(asker.clone(), hub.sink())
                .expect("the back desk exists when the hub does")
        }) as AgentFactory
    });
    let coordinator = Arc::new(Coordinator::with_background(
        factory,
        background_factory,
        events_tx.clone(),
    ));
    // "Do you mean FreeBSD?" / "yes": the turn starts the task itself.
    let start = |chosen: bool| {
        let (coordinator, hub) = (
            Arc::downgrade(&coordinator),
            hub.as_ref().map(Arc::downgrade),
        );
        let cards = confirmer.clone();
        Arc::new(move |request: &str, consent| {
            let coordinator = coordinator.upgrade()?;
            let handed = if chosen {
                // Behind a step that waits for his answer it might never run,
                // and on a back desk that did not start it cannot.
                let broken = |h: &Arc<Hub>| h.back.life.could_not_start();
                let hub = hub.as_ref().and_then(|h| h.upgrade());
                if cards.background_waiting() || hub.as_ref().is_none_or(broken) {
                    return None;
                }
                coordinator.start_chosen(request, consent)
            } else {
                coordinator.start_background(request, consent)
            };
            // One that waits its turn counts on the pill's chip already.
            if let Some(hub) = hub.as_ref().and_then(|h| h.upgrade()) {
                hub.refresh_count(std::time::Duration::from_millis(50));
            }
            handed
        })
    };
    parts.door.connect(start(false));
    if by_context {
        parts.door.connect_chosen(start(true));
    }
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
        // A background step's card and question say where it happens.
        confirmer.with_place(hub.place.clone());
        tracing::info!("background tasks run on the back desk");
        hub.attach(&coordinator);
        // A chosen task he took back: its open question ends with it.
        let (cards, h) = (confirmer.clone(), Arc::downgrade(hub));
        coordinator.on_withdrawn(Arc::new(move || {
            cards.stop_background();
            if let Some(hub) = h.upgrade() {
                hub.refresh_count(std::time::Duration::from_millis(100));
            }
        }));
        // A download that ends after its task says so in one line.
        let v = Arc::downgrade(&voice);
        hub.on_speak(Arc::new(move |line: String| {
            if let Some(v) = v.upgrade() {
                tokio::spawn(async move { v.speak(&line).await });
            }
        }));
        hub.back.life.reap_leftovers().await;
        hub.back.life.watch_idle();
    }
    // After a request runs out of steps: offer it once more on a stronger model.
    let offer = Arc::new(retry::Offer::default());
    if let Some(strong) = cfg.model.escalation() {
        match cc_providers::chat_model(&strong, parts.secrets.get(strong.provider)) {
            Ok(model) => coordinator.set_strong_model(model),
            Err(e) => tracing::info!("no stronger model for retries: {e}"),
        }
    }
    // Problem reports (`[report]`, off by default): none is built otherwise.
    let reporter = reporter(&cfg, &parts, &voice, &ui, notifier.clone());
    if let Some(r) = &reporter {
        let (reminders, offer) = (reminders.as_ref().map(Arc::downgrade), offer.clone());
        let (cards, hub) = (Arc::downgrade(&confirmer), hub.as_ref().map(Arc::downgrade));
        r.watch(Arc::new(move || crate::report::Elsewhere {
            reminder: reminders
                .as_ref()
                .and_then(|r| r.upgrade())
                .is_some_and(|r| r.is_delivering()),
            retry_open: offer.is_open(),
            // Answered through the interceptor, not the floor: a "yes" meant
            // for them must never become consent to a report.
            question: cards.upgrade().is_some_and(|c| c.background_waiting())
                || hub
                    .as_ref()
                    .and_then(|h| h.upgrade())
                    .is_some_and(|h| h.handoff_waiting()),
        }));
        let weak = Arc::downgrade(r);
        voice.on_not_caught(Arc::new(move || {
            if let Some(r) = weak.upgrade() {
                r.not_caught();
            }
        }));
        r.start(parts.crashed);
    }
    coordinator.set_interceptor(intercept::interceptor(
        hub.as_ref(),
        reminders.as_ref(),
        cmd_tx.clone(),
        confirmer.clone(),
        voice.clone(),
        intercept::Retries {
            offer: offer.clone(),
            coordinator: Arc::downgrade(&coordinator),
        },
        reporter.clone(),
    ));
    voice.start_hands_free(coordinator.clone(), parts.model.clone());
    // What runs for the whole session: ended on a restart (a quit ends the process).
    let mut tasks: Vec<tokio::task::AbortHandle> = Vec::new();
    tasks.extend(voice.start_idle_reminder().map(|t| t.abort_handle()));
    {
        let (voice, model) = (voice.clone(), parts.model.clone());
        tokio::spawn(async move { voice.greet(model).await });
    }
    // A background step waiting for approval is asked aloud as well as on its card,
    // so it can't sit unseen. Spoken as a reply, so a plain "yes" works right after.
    if hub.is_some() && cfg.background.announce {
        let voice = voice.clone();
        confirmer.on_background_review(Arc::new(
            move |action: &cc_core::Action,
                  previous: Option<&cc_core::Action>,
                  about: &cc_core::action::about::About,
                  hush: &crate::voice::Hush| {
                let question =
                    cc_core::session::question::background_review_question(action, previous, about);
                let (voice, hush) = (voice.clone(), hush.clone());
                // Falls silent the moment it is answered, by any route.
                tokio::spawn(async move { voice.ask_until(&question, &hush).await });
            },
        ));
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
        tasks.push(r.start_runner().abort_handle());
    }
    // The pill's hidden-apps menu follows the policy.
    tasks.push(crate::privacy::watch(parts.privacy.clone(), ui.clone()).abort_handle());
    let learner = parts.memory.clone().map(|memory| {
        // Load the search model now, so the first request does not wait for it.
        let m = memory.clone();
        tokio::task::spawn_blocking(move || m.warm_up());
        if let Some(problem) = memory.take_problem() {
            let _ = ui.try_send(UiEvent::Notice(problem));
        }
        let model = crate::memory::learning_model(&cfg, &parts.model, parts.secrets.as_ref());
        Arc::new(Learner::new(memory, model))
    });
    let learner = learner.filter(|_| cfg.memory.learn);
    if let Some(learner) = &learner {
        let (learner, ui, v) = (learner.clone(), ui.clone(), voice.clone());
        voice.on_live_speech(Arc::new(move |said: String| {
            let heard = events::learn(learner.clone(), ui.clone(), v.clone(), said, vec![]);
            tokio::spawn(async move {
                heard.await;
            });
        }));
    }

    // Fan agent events out to the panel and the speaker.
    let fan_out = tokio::spawn(events::fan_out(
        events_rx,
        ui.clone(),
        voice.clone(),
        hub.clone(),
        learner,
        cfg.background.announce,
        events::After {
            retry: coordinator.has_strong_model().then(|| events::Retry {
                offer,
                open: std::time::Duration::from_millis(cfg.voice.follow_up_ms.into()),
            }),
            reporter: reporter.clone(),
            narrator: narrator(&cfg),
            cues,
            patience: parts.patience,
            reminders: reminders.as_ref().map(Arc::downgrade),
            waiting: {
                let cards = Arc::downgrade(&confirmer);
                Arc::new(move || cards.upgrade().is_some_and(|c| c.foreground_waiting()))
            },
        },
    ));
    tasks.push(fan_out.abort_handle());

    commands::Loop {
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
    }
    .run(cmd_rx, req_rx)
    .await
}

/// The narrator: with `voice.narrate_steps`, each on-screen step is announced
/// too, except the ones the agent asks about or refuses.
fn narrator(cfg: &Config) -> crate::narrate::Narrator {
    if cfg.voice.narrate_steps {
        crate::narrate::Narrator::with_steps()
    } else {
        crate::narrate::Narrator::default()
    }
}

/// The problem reporter when `report.enabled`: its questions aloud when there
/// is a voice (whatever `control.approve_by` says: this sends data off the
/// machine), else on a card.
fn reporter(
    cfg: &Config,
    parts: &Parts,
    voice: &Arc<Voice>,
    ui: &async_channel::Sender<UiEvent>,
    notifier: Option<Arc<dyn Notifier>>,
) -> Option<Arc<crate::report::Reporter>> {
    use crate::approve::{Hearing, Rules, VoiceHearing};
    if !crate::report::wanted(cfg) {
        return None;
    }
    let hearing: Option<Arc<dyn Hearing>> = parts.hearing.clone().or_else(|| {
        (cfg.voice.mode == cc_core::config::VoiceMode::Pipeline)
            .then(|| Arc::new(VoiceHearing::new(voice.clone())) as Arc<dyn Hearing>)
    });
    let rules = Rules {
        wake: voice.wake_phrase().map(str::to_string),
        ..Rules::from_config(&cfg.control)
    };
    let consent = crate::report::Consent::new(
        hearing,
        rules,
        voice.floor(),
        voice.clone(),
        ui.clone(),
        notifier,
    );
    crate::report::Reporter::new(cfg, parts, consent)
}
