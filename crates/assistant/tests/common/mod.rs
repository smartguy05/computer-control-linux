//! A running `cc_assistant::session` with no platform: a scripted
//! [`MockModel`], a [`MockDesktop`], an optional [`MockBackDesk`], a recording
//! overlay, voice off and no speaker. Shared by the session tests.

#![allow(dead_code)]

pub mod approve;

use async_trait::async_trait;
use cc_assistant::approve::{Hearing, ScriptedHearing};
use cc_assistant::session::{self, Channels, Request, Shell};
use cc_assistant::{
    About, BackDeskLife, BackHost, Host, NoSecrets, Notifier, OverlayCaps, OverlaySink, Parts,
    PeekFrame, PeekSource, ReportHost, UiCommand, UiEvent,
};
use cc_core::AgentEvent;
use cc_core::action::Button;
use cc_core::config::{ApproveBy, Config, ConfirmPolicy, ProviderKind, VoiceMode};
use cc_core::memory::Memory;
use cc_core::privacy::Policy;
use cc_core::testing::{MockBackDesk, MockDesktop, MockLauncher, MockModel, MockTracker};
use cc_core::traits::{Desktop, IssueTracker};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// How long a test waits for something that should happen.
pub const PATIENCE: Duration = Duration::from_secs(10);

/// Counts the back desk's lifecycle calls.
#[derive(Default)]
pub struct Life {
    pub reaped: AtomicUsize,
    pub stopped: AtomicUsize,
}

#[async_trait]
impl BackDeskLife for Life {
    async fn reap_leftovers(&self) {
        self.reaped.fetch_add(1, Ordering::SeqCst);
    }
    fn watch_idle(&self) {}
    async fn stop(&self) {
        self.stopped.fetch_add(1, Ordering::SeqCst);
    }
}

pub struct NoPeek;

#[async_trait]
impl PeekSource for NoPeek {
    fn size(&self) -> (u32, u32) {
        (1280, 800)
    }
    async fn frame(&self) -> cc_core::Result<Option<PeekFrame>> {
        Ok(None)
    }
    async fn move_pixels(&self, _x: f64, _y: f64) -> cc_core::Result<()> {
        Ok(())
    }
    async fn button(&self, _button: Button, _pressed: bool) -> cc_core::Result<()> {
        Ok(())
    }
    async fn wheel(&self, _steps: i32) -> cc_core::Result<()> {
        Ok(())
    }
    async fn keysym(&self, _keysym: u32, _pressed: bool) -> cc_core::Result<()> {
        Ok(())
    }
}

/// An overlay that records the calls it gets, by name.
#[derive(Default)]
pub struct Recorder {
    calls: Mutex<Vec<String>>,
    /// `show_entry` never returns (an overlay that stopped answering).
    hang_entry: bool,
}

impl Recorder {
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    fn log(&self, call: &str) -> cc_core::Result<()> {
        self.calls.lock().unwrap().push(call.to_string());
        Ok(())
    }
}

#[async_trait]
impl OverlaySink for Recorder {
    async fn set_state(&self, _: &str) -> cc_core::Result<()> {
        self.log("set_state")
    }
    async fn caption(&self, _: &str, _: &str) -> cc_core::Result<()> {
        self.log("caption")
    }
    async fn highlight(&self, _: f64, _: f64, _: f64, _: f64, _: &str) -> cc_core::Result<()> {
        self.log("highlight")
    }
    async fn pointer(&self, _: f64, _: f64) -> cc_core::Result<()> {
        self.log("pointer")
    }
    async fn clear_annotations(&self) -> cc_core::Result<()> {
        self.log("clear_annotations")
    }
    async fn review(&self, _: u64, _: &str, _: &str, _: u32) -> cc_core::Result<()> {
        self.log("review")
    }
    async fn ask(&self, _: u64, _: &str, _: &str) -> cc_core::Result<()> {
        self.log("ask")
    }
    async fn dismiss(&self, _: u64) -> cc_core::Result<()> {
        self.log("dismiss")
    }
    async fn show_entry(&self) -> cc_core::Result<()> {
        self.log("show_entry")?;
        if self.hang_entry {
            std::future::pending::<()>().await;
        }
        Ok(())
    }
    async fn card(&self, _: u64, _: &str, _: &str, _: &[String]) -> cc_core::Result<()> {
        self.log("card")
    }
    async fn set_background(&self, _: u32) -> cc_core::Result<()> {
        self.log("set_background")
    }
    async fn annotate(&self, _: &str) -> cc_core::Result<()> {
        self.log("annotate")
    }
    async fn show_image(&self, _: u64, _: &str, _: &str) -> cc_core::Result<()> {
        self.log("show_image")
    }
    async fn set_privacy(&self, _: &str) -> cc_core::Result<()> {
        self.log("set_privacy")
    }
}

/// A notifier that records the titles it is asked to show and dismisses them.
#[derive(Default)]
pub struct Notes(pub Mutex<Vec<String>>);

impl Notes {
    pub fn titles(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

#[async_trait]
impl Notifier for Notes {
    async fn notify(&self, title: &str, _summary: &str, _buttons: &[String]) -> Option<String> {
        self.0.lock().unwrap().push(title.to_string());
        None
    }
}

/// What the session under test is given.
#[derive(Default)]
pub struct Setup {
    /// The model's replies, in order, shared by every agent and the learner.
    pub replies: Vec<&'static str>,
    /// Screen context and actions on (input steps then ask for confirmation).
    pub control: bool,
    /// Offer a back desk (kept only with `control`): background tasks run.
    pub back: bool,
    /// Connect the recording overlay.
    pub overlay: bool,
    /// Memory on, in a temporary folder, with learning on.
    pub learn: bool,
    /// The overlay shows cards (`OverlayCaps::cards`).
    pub cards: bool,
    /// The overlay's `show_entry` never returns.
    pub overlay_hangs: bool,
    /// `control.approve_by` (card by default).
    pub approve_by: ApproveBy,
    /// Spoken approvals' speaker and microphone (`Parts::hearing`).
    pub hearing: Option<Arc<ScriptedHearing>>,
    /// `voice.mode` (off by default; there is never a speaker).
    pub voice: Option<VoiceMode>,
    /// `control.confirm` (the default policy otherwise).
    pub confirm: Option<ConfirmPolicy>,
    /// `[report]` on: repo `helper/reports`, reporter "Grandpa", helper "Anthony".
    pub report: bool,
    /// `report.files_repo` set too (a screenshot can be offered).
    pub files_repo: bool,
    /// Problem reports' tracker (`Parts::reports`, the outbox in `dir/reports`).
    pub tracker: Option<Arc<MockTracker>>,
    /// The last run crashed (`Parts::crashed`).
    pub crashed: bool,
    /// The outbox remembers a "no" to a report an hour ago (a restart since).
    pub declined_before: bool,
}

/// The session's other ends, and the mocks it drives.
pub struct Running {
    pub ui: async_channel::Receiver<UiEvent>,
    pub commands: mpsc::UnboundedSender<UiCommand>,
    pub requests: mpsc::UnboundedSender<Request>,
    pub model: Arc<MockModel>,
    pub desktop: Arc<MockDesktop>,
    pub back: Arc<MockBackDesk>,
    pub life: Arc<Life>,
    pub privacy: Arc<Policy>,
    pub overlay: Arc<Recorder>,
    pub memory: Option<Arc<Memory>>,
    pub notes: Arc<Notes>,
    pub session: JoinHandle<()>,
    pub dir: tempfile::TempDir,
}

/// The config the session runs with: the demo provider (no key), voice off
/// with no speaker, pictures and reports in `dir`.
pub fn config(setup: &Setup, dir: &std::path::Path) -> Config {
    let mut cfg = Config::default();
    cfg.model.provider = ProviderKind::Demo;
    cfg.ui.output_dir = dir.join("out").to_string_lossy().into_owned();
    cfg.ui.tray = false;
    cfg.voice.mode = VoiceMode::Off;
    cfg.voice.output_device = "no such speaker (test)".into();
    cfg.control.screen_context = setup.control;
    cfg.control.allow_actions = setup.control;
    cfg.memory.learn = setup.learn;
    cfg.control.approve_by = setup.approve_by;
    if let Some(mode) = setup.voice {
        cfg.voice.mode = mode;
    }
    if let Some(confirm) = setup.confirm {
        cfg.control.confirm = Some(confirm);
    }
    if setup.report {
        cfg.report.enabled = true;
        cfg.report.repo = "helper/reports".into();
        cfg.report.reporter = "Grandpa".into();
        cfg.report.helper_name = "Anthony".into();
    }
    if setup.files_repo {
        cfg.report.files_repo = "helper/report-files".into();
    }
    cfg
}

/// Start a session as `setup` describes.
pub fn start(setup: Setup) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(&setup, dir.path());
    let model = Arc::new(MockModel::new(setup.replies.iter().copied()));
    let desktop = Arc::new(MockDesktop::default());
    let back = Arc::new(MockBackDesk::default());
    let life = Arc::new(Life::default());
    let privacy = Arc::new(Policy::new(&[], None));
    let host = Host {
        desktop: Some(desktop.clone() as Arc<dyn Desktop>),
        back: setup.back.then(|| BackHost {
            desk: back.clone(),
            life: life.clone(),
            peek: Arc::new(NoPeek),
        }),
        platform: cc_tools::Platform {
            launcher: Arc::new(MockLauncher::default()),
            index: None,
        },
        secrets: Arc::new(NoSecrets),
        privacy: privacy.clone(),
    };
    let mut parts = Parts::new(&cfg, host).unwrap();
    parts.model = model.clone();
    parts.hearing = setup.hearing.clone().map(|h| h as Arc<dyn Hearing>);
    parts.about = About {
        version: "9.9.9".into(),
        log: None,
    };
    parts.crashed = setup.crashed;
    if setup.declined_before {
        let now = jiff::Timestamp::now();
        let kept = cc_core::report::Remembered {
            quiet_until: Some(now + jiff::SignedDuration::from_hours(5)),
            offers: vec![now - jiff::SignedDuration::from_hours(1)],
        };
        cc_core::report::Outbox::open(&dir.path().join("reports"))
            .remember(&kept)
            .unwrap();
    }
    parts.reports = setup.tracker.clone().map(|t| ReportHost {
        tracker: t as Arc<dyn IssueTracker>,
        dir: dir.path().join("reports"),
    });
    let memory = setup
        .learn
        .then(|| Arc::new(Memory::open(&dir.path().join("memory"), &cfg.memory)));
    parts.memory = memory.clone();
    let overlay = Arc::new(Recorder {
        hang_entry: setup.overlay_hangs,
        ..Recorder::default()
    });
    let notes = Arc::new(Notes::default());
    let shell = Shell {
        overlay: setup
            .overlay
            .then(|| overlay.clone() as Arc<dyn OverlaySink>),
        caps: OverlayCaps {
            cards: setup.cards,
            ..OverlayCaps::default()
        },
        notifier: Some(notes.clone() as Arc<dyn Notifier>),
    };
    let (ui_tx, ui) = async_channel::unbounded();
    let (commands, command_rx) = mpsc::unbounded_channel();
    let (requests, request_rx) = mpsc::unbounded_channel();
    let channels = Channels {
        ui: ui_tx,
        commands: commands.clone(),
        command_rx,
        requests: request_rx,
    };
    let session = tokio::spawn(session::run(cfg, parts, shell, channels));
    Running {
        ui,
        commands,
        requests,
        model,
        desktop,
        back,
        life,
        privacy,
        overlay,
        memory,
        notes,
        session,
        dir,
    }
}

impl Running {
    pub fn send(&self, command: UiCommand) {
        self.commands.send(command).expect("the session is running");
    }

    pub fn request(&self, request: Request) {
        self.requests.send(request).expect("the session is running");
    }

    /// The next UI event that `pick` accepts (others are skipped).
    pub async fn until(&self, what: &str, pick: impl Fn(&UiEvent) -> bool) -> UiEvent {
        let wait = async {
            loop {
                let e = self
                    .ui
                    .recv()
                    .await
                    .unwrap_or_else(|_| panic!("the session ended before {what}"));
                if pick(&e) {
                    return e;
                }
            }
        };
        tokio::time::timeout(PATIENCE, wait)
            .await
            .unwrap_or_else(|_| panic!("no {what} within {PATIENCE:?}"))
    }

    /// Whether no UI event that `pick` accepts arrives within `ms`.
    pub async fn none_within(&self, ms: u64, pick: impl Fn(&UiEvent) -> bool) -> bool {
        let wait = async {
            while let Ok(e) = self.ui.recv().await {
                if pick(&e) {
                    return false;
                }
            }
            true
        };
        tokio::time::timeout(Duration::from_millis(ms), wait)
            .await
            .unwrap_or(true)
    }

    /// The agent event that `pick` accepts.
    pub async fn agent(&self, what: &str, pick: impl Fn(&AgentEvent) -> bool) -> AgentEvent {
        match self
            .until(what, |e| matches!(e, UiEvent::Agent(a) if pick(a)))
            .await
        {
            UiEvent::Agent(a) => a,
            _ => unreachable!(),
        }
    }

    /// Quit, and check the session ends and closes the UI channel.
    pub async fn quit(self) {
        self.send(UiCommand::Quit);
        tokio::time::timeout(PATIENCE, self.session)
            .await
            .expect("the session ends after Quit")
            .expect("the session ends without a panic");
        let drained =
            tokio::time::timeout(PATIENCE, async { while self.ui.recv().await.is_ok() {} }).await;
        assert!(drained.is_ok(), "Quit closes the UI channel");
    }
}

/// A foreground input step (asks for confirmation under `confirm = "every"`).
pub const CLICK: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the button"}"#;

/// A background step that waits for the user's approval.
pub const RISKY: &str =
    r#"{"action":"click","x":0.5,"y":0.5,"message":"Send the message","review":true}"#;
