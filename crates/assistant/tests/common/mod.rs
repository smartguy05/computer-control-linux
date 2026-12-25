//! A running `cc_assistant::session` with no platform: a scripted
//! [`MockModel`], a [`MockDesktop`], an optional [`MockBackDesk`], a recording
//! overlay, voice off and no speaker. Shared by the session tests.

#![allow(dead_code)]

pub mod approve;
pub mod gate;
pub mod pill;
mod recorder;
pub mod report;
pub mod shown;
pub mod transfers;

pub use recorder::Recorder;

use async_trait::async_trait;
use cc_assistant::approve::{Hearing, ScriptedHearing};
use cc_assistant::session::{self, Channels, Request, Shell};
use cc_assistant::voice::{RecordingSounds, Sounds};
use cc_assistant::{
    About, BackDeskLife, BackHost, Host, NoSecrets, Notifier, OverlayCaps, OverlaySink, Parts,
    PeekFrame, PeekSource, ReportHost, UiCommand, UiEvent,
};
use cc_core::AgentEvent;
use cc_core::action::Button;
use cc_core::config::{ApproveBy, Config, ConfirmPolicy, ProviderKind, VoiceMode};
use cc_core::memory::Memory;
use cc_core::privacy::Policy;
use cc_core::testing::{
    BackCall, MockBackDesk, MockDesktop, MockFolders, MockLauncher, MockModel, MockTracker,
};
use cc_core::traits::{Desktop, IssueTracker};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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
    /// What it needs is missing (`BackDeskLife::ready`).
    pub missing: bool,
    /// The back desk that fails to start once a task needs it
    /// (`BackDeskLife::could_not_start`).
    pub broken: Option<Arc<MockBackDesk>>,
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
    fn ready(&self) -> bool {
        !self.missing
    }
    fn could_not_start(&self) -> bool {
        let begun = |b: &Arc<MockBackDesk>| b.calls().contains(&BackCall::BeginTask);
        self.broken.as_ref().is_some_and(begun)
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

/// A notification: its title, summary and buttons.
pub type Note = (String, String, Vec<String>);

/// A notifier that records what it is asked to show and dismisses it, or
/// presses the button `choose` names.
#[derive(Default)]
pub struct Notes {
    shown: Mutex<Vec<Note>>,
    pub choose: Mutex<Option<String>>,
    /// Nobody presses a button or closes it.
    hangs: AtomicBool,
    waiting: AtomicUsize,
}

impl Notes {
    pub fn all(&self) -> Vec<Note> {
        self.shown.lock().unwrap().clone()
    }

    pub fn hang(&self) {
        self.hangs.store(true, Ordering::SeqCst);
    }

    /// Notifications that wait for a button.
    pub fn waiting(&self) -> usize {
        self.waiting.load(Ordering::SeqCst)
    }

    pub fn titles(&self) -> Vec<String> {
        self.all().into_iter().map(|(title, ..)| title).collect()
    }
}

/// Counts a notification that waits while it lives.
struct Waits<'a>(&'a AtomicUsize);

impl Drop for Waits<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl Notifier for Notes {
    async fn notify(&self, title: &str, summary: &str, buttons: &[String]) -> Option<String> {
        let note = (title.into(), summary.into(), buttons.to_vec());
        self.shown.lock().unwrap().push(note);
        if self.hangs.load(Ordering::SeqCst) {
            self.waiting.fetch_add(1, Ordering::SeqCst);
            let _waits = Waits(&self.waiting);
            return std::future::pending().await;
        }
        self.choose.lock().unwrap().clone()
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
    /// Something the back desk needs is not installed.
    pub back_missing: bool,
    /// The back desk fails to start: no screenshot there.
    pub back_broken: bool,
    /// Beginning a task on the back desk waits here (`gate::Gate`).
    pub gate: Option<Arc<gate::Gate>>,
    /// The `background` tool (then the only one) returns only once this holds.
    pub late_tool: Option<gate::Until>,
    /// Connect the recording overlay.
    pub overlay: bool,
    /// Memory on, in a temporary folder, with learning on.
    pub learn: bool,
    /// A schedule in the temporary folder, and only its tool.
    pub schedule: bool,
    /// An overlay that comes and goes (`Shell::link`).
    pub link: Option<cc_assistant::OverlayLink>,
    /// The overlay shows cards (`OverlayCaps::cards`).
    pub cards: bool,
    /// The overlay's `show_entry` never returns.
    pub overlay_hangs: bool,
    /// `control.approve_by` (card by default).
    pub approve_by: ApproveBy,
    /// Spoken approvals' speaker and microphone (`Parts::hearing`).
    pub hearing: Option<Arc<ScriptedHearing>>,
    /// The same, of the test's own kind.
    pub own_hearing: Option<Arc<dyn Hearing>>,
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
    /// Reports already waiting in the outbox, queued this long ago.
    pub queued: Vec<jiff::SignedDuration>,
    /// An app marked sensitive is on screen (`report::HIDDEN_ID`).
    pub hidden_app: bool,
    /// The screen cannot be seen (`MockDesktop::with_blocked`): the computer is
    /// locked, a permission prompt is up.
    pub blocked: Option<cc_core::ScreenBlock>,
    /// The window in front, as (app, title) (`MockDesktop::with_focused`).
    pub focused: Option<(&'static str, &'static str)>,
    /// `report.max_per_day` (the default otherwise).
    pub max_per_day: Option<u32>,
    /// Hear the session's lines and tones (`Parts::sounds`).
    pub sounds: Option<Arc<RecordingSounds>>,
    /// How long the model takes over each reply (none by default).
    pub model_delay: std::time::Duration,
    /// When "Still working on it." is due (`Parts::patience`; the default otherwise).
    pub patience: Option<cc_assistant::voice::Patience>,
    /// A last change to the config (after everything above).
    pub tweak: Option<fn(&mut Config)>,
    /// Hear of downloads and copies from these (`Parts::with_transfers`).
    pub folders: Option<Arc<MockFolders>>,
    /// Where his home and downloads folders are, for those.
    pub his: transfers::His,
    /// Run `session::run_restartable` (its end in [`Running::ended`]).
    pub restartable: bool,
}

/// The session's other ends, and the mocks it drives.
pub struct Running {
    pub ui: async_channel::Receiver<UiEvent>,
    pub commands: mpsc::UnboundedSender<UiCommand>,
    pub requests: mpsc::UnboundedSender<Request>,
    pub model: Arc<MockModel>,
    pub desktop: Arc<MockDesktop>,
    pub back: Arc<MockBackDesk>,
    /// What opened on his own screen.
    pub launcher: Arc<MockLauncher>,
    pub life: Arc<Life>,
    pub privacy: Arc<Policy>,
    pub overlay: Arc<Recorder>,
    pub memory: Option<Arc<Memory>>,
    pub notes: Arc<Notes>,
    pub session: JoinHandle<()>,
    /// How `run_restartable` ended (with [`Setup::restartable`]).
    pub ended: Option<tokio::sync::oneshot::Receiver<session::Ended>>,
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
    report::configure(setup, &mut cfg);
    if let Some(tweak) = setup.tweak {
        tweak(&mut cfg);
    }
    cfg
}

/// Start a session as `setup` describes.
pub fn start(setup: Setup) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(&setup, dir.path());
    let model = Arc::new(MockModel::new(setup.replies.iter().copied()).delayed(setup.model_delay));
    let (privacy, desktop) = report::screen(&setup);
    let back = Arc::new(MockBackDesk {
        screen: if setup.back_broken {
            MockDesktop::with_capture_error("back desk start: gnome-shell did not come up")
        } else {
            MockDesktop::default()
        },
        ..MockBackDesk::default()
    });
    let life = Arc::new(Life {
        missing: setup.back_missing,
        broken: setup.back_broken.then(|| back.clone()),
        ..Life::default()
    });
    let launcher = Arc::new(MockLauncher::default());
    let host = Host {
        desktop: Some(desktop.clone() as Arc<dyn Desktop>),
        back: setup.back.then(|| BackHost {
            desk: gate::desk(&setup, back.clone()),
            life: life.clone(),
            peek: Arc::new(NoPeek),
        }),
        platform: cc_tools::Platform {
            launcher: launcher.clone(),
            index: None,
        },
        secrets: Arc::new(NoSecrets),
        privacy: privacy.clone(),
    };
    let mut parts = Parts::new(&cfg, host).unwrap();
    if let Some(folders) = setup.folders.clone() {
        parts = parts.with_transfers(transfers::host(folders, dir.path(), setup.his));
    }
    parts.model = model.clone();
    let scripted = setup.hearing.clone().map(|h| h as Arc<dyn Hearing>);
    parts.hearing = setup.own_hearing.clone().or(scripted);
    parts.tools = gate::tools(&setup, parts.tools);
    parts.sounds = setup.sounds.clone().map(|s| s as Arc<dyn Sounds>);
    if let Some(patience) = setup.patience {
        parts.patience = patience;
    }
    parts.about = About {
        version: "9.9.9".into(),
        log: None,
    };
    parts.crashed = setup.crashed;
    report::seed(&setup, dir.path());
    parts.reports = setup.tracker.clone().map(|t| ReportHost {
        tracker: t as Arc<dyn IssueTracker>,
        dir: dir.path().join("reports"),
    });
    let memory = setup
        .learn
        .then(|| Arc::new(Memory::open(&dir.path().join("memory"), &cfg.memory)));
    parts.memory = memory.clone();
    if setup.schedule {
        let schedule = Arc::new(cc_core::schedule::Schedule::open(
            dir.path().join("schedule.json"),
        ));
        parts.schedule = Some(schedule.clone());
        let tool = cc_tools::schedule::ScheduleTool {
            schedule,
            tasks: true,
            door: Default::default(),
        };
        parts.tools = cc_core::session::ToolBox::new(vec![Arc::new(tool)]);
    }
    let overlay = Arc::new(Recorder::new(setup.overlay_hangs));
    let notes = Arc::new(Notes::default());
    let shell = Shell {
        overlay: setup
            .overlay
            .then(|| overlay.clone() as Arc<dyn OverlaySink>),
        caps: OverlayCaps {
            cards: setup.cards,
            ..OverlayCaps::default()
        },
        link: setup.link.clone(),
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
    let (ended_tx, ended) = tokio::sync::oneshot::channel();
    let session = if setup.restartable {
        tokio::spawn(async move {
            let _ = ended_tx.send(session::run_restartable(cfg, parts, shell, channels).await);
        })
    } else {
        tokio::spawn(session::run(cfg, parts, shell, channels))
    };
    let ended = setup.restartable.then_some(ended);
    Running {
        ui,
        commands,
        requests,
        model,
        desktop,
        back,
        launcher,
        life,
        privacy,
        overlay,
        memory,
        notes,
        session,
        ended,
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
