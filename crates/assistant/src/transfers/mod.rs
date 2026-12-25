//! Telling him when a download or a copy is really done (the owner,
//! 2026-12-24: "the goal is to get better notifications when done").
//!
//! From the step that starts one (`cc_core::transfer::starts`) a
//! [`FolderWatcher`] tells what happens to its files and a
//! `cc_core::transfer::Tracker` when it is over. Until then the end line of
//! the turn, or of the background task, is held; then he is told once
//! ([`words`]): aloud, in a desktop notification and in the panel. No model is
//! asked and nothing is watched otherwise.
//!
//! [`group`]: what one task started. [`place`]: which folder is watched for a
//! step. [`watch`]: following the agents' events and the files. [`reply`]: what
//! of the turn's own words waits for the end. [`tell`]: the end. [`say`]: when
//! it is said.

mod group;
mod place;
mod reply;
mod say;
mod tell;
mod watch;
pub mod words;

use crate::background::Hub;
use crate::voice::Voice;
use crate::{Notifier, Parts, UiEvent};
use cc_core::config::BackgroundConfig;
use cc_core::event::WorkerId;
use cc_core::home::HisFolders;
use cc_core::traits::{AppLauncher, FolderWatcher, Tool};
use cc_core::transfer::Rules;
use cc_core::workers::is_background;
use cc_tools::wait::Waits;
use group::Group;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::task::AbortHandle;
use watch::Begins;

pub(crate) use tell::AtReply;

/// What the session needs to hear of a download's end
/// ([`Parts::with_transfers`](crate::Parts::with_transfers)). Without it (a
/// platform that has no watcher) every end line is said at once, as before.
#[derive(Clone)]
pub struct TransferHost {
    pub watcher: Arc<dyn FolderWatcher>,
    /// Where downloads land when the step names no folder.
    pub folders: Vec<PathBuf>,
    /// His own folders.
    pub home: Option<PathBuf>,
    /// `None`: the usual ones, with `background.stall_minutes`.
    pub rules: Option<Rules>,
}

impl TransferHost {
    /// On this computer: his downloads folder, as the back desk's browser
    /// uses it too (`cc_tools::handoff::result::download_dirs`).
    pub fn new(watcher: Arc<dyn FolderWatcher>) -> Self {
        Self {
            watcher,
            folders: cc_tools::handoff::result::download_dirs(),
            home: cc_core::home::home_dir(),
            rules: None,
        }
    }

    /// His folders, wherever they are.
    pub(crate) fn his(&self) -> HisFolders {
        HisFolders::new(self.home.as_deref(), &self.folders)
    }

    /// The waits to use with `cfg`.
    pub(crate) fn rules(&self, cfg: &BackgroundConfig) -> Rules {
        self.rules.unwrap_or_else(|| Rules {
            stall: Duration::from_secs(60 * u64::from(cfg.stall_minutes.max(1))),
            ..Rules::default()
        })
    }
}

/// Whether he may be told something now: nothing of his runs or waits for his
/// answer.
pub(crate) type Quiet = Arc<dyn Fn() -> bool + Send + Sync>;

/// What tells him.
pub(crate) struct Ways {
    pub voice: Arc<Voice>,
    pub ui: async_channel::Sender<UiEvent>,
    pub launcher: Arc<dyn AppLauncher>,
    /// Used with the overlay's cards too.
    pub notifier: Option<Arc<dyn Notifier>>,
    /// Lines come after what is still to be said of the events before.
    pub told: crate::approve::Told,
    pub quiet: Quiet,
}

/// The downloads and copies under way.
pub(crate) struct Transfers {
    host: TransferHost,
    rules: Rules,
    /// `background.tell_when_done`. Off: only the back desk's browser is kept
    /// open under a download.
    tells: bool,
    /// `background.announce`.
    aloud: bool,
    ways: Ways,
    hub: OnceLock<Weak<Hub>>,
    /// The primary assistant waits with the `wait_for` tool: which wait, 0
    /// for none.
    tool_waits: AtomicU64,
    /// What the steps started, for that tool.
    waits: Waits,
    now: Mutex<Now>,
    /// The desktop notifications that wait for their button.
    notices: Mutex<Vec<AbortHandle>>,
    /// Something ended, or was answered: a line that waits may be said now.
    changed: Notify,
    me: Weak<Self>,
}

#[derive(Default)]
struct Now {
    groups: Vec<Group>,
    /// What each running turn was asked, in his words when they are.
    turns: HashMap<WorkerId, Asked>,
    /// A command typed and not run yet, by who typed it.
    typed: HashMap<WorkerId, Begins>,
    next: u64,
}

#[derive(Clone, Default)]
struct Asked {
    request: String,
    thing: Option<String>,
}

impl Transfers {
    /// `waits`: shared with the `wait_for` tools.
    pub fn new(host: TransferHost, cfg: &BackgroundConfig, ways: Ways, waits: Waits) -> Arc<Self> {
        let all = Arc::new_cyclic(|me: &Weak<Self>| Self {
            rules: host.rules(cfg),
            host,
            tells: cfg.tell_when_done,
            aloud: cfg.announce,
            ways,
            hub: OnceLock::new(),
            tool_waits: AtomicU64::new(0),
            waits: waits.clone(),
            now: Mutex::default(),
            notices: Mutex::default(),
            changed: Notify::new(),
            me: me.clone(),
        });
        let me = Arc::downgrade(&all);
        waits.connect(move |worker| {
            let me = me.upgrade();
            me.map_or_else(Vec::new, |t| t.started(worker))
        });
        all
    }

    /// Where `worker`'s steps write.
    fn started(&self, worker: WorkerId) -> Vec<cc_tools::wait::Started> {
        let now = self.now();
        let groups = now.groups.iter();
        groups
            .filter(|g| g.worker == worker && !g.silent)
            .flat_map(|g| g.parts.iter().map(|p| p.started()))
            .collect()
    }

    /// The hub, told when a background task's download is over.
    pub fn attach(&self, hub: &Arc<Hub>) {
        let _ = self.hub.set(Arc::downgrade(hub));
    }

    pub fn home(&self) -> Option<PathBuf> {
        self.host.home.clone()
    }

    /// Where downloads land.
    pub fn folders(&self) -> Vec<PathBuf> {
        self.host.folders.clone()
    }

    fn hub(&self) -> Option<Arc<Hub>> {
        self.hub.get()?.upgrade()
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// End every wait and say nothing more about it (Stop). A background task
    /// that still works goes on, and so does its watch.
    pub fn stop(&self) {
        self.drop_groups(|g| !is_background(g.worker) || g.turn_over);
    }

    /// End everything (quit, restart), also what waits for a notification's
    /// button.
    pub fn stop_all(&self) {
        self.drop_groups(|_| true);
        let mut notices = self.notices.lock().unwrap_or_else(|e| e.into_inner());
        notices.drain(..).for_each(|n| n.abort());
    }

    /// End the background tasks' waits; whether there was one.
    pub fn stop_background(&self) -> bool {
        self.drop_groups(|g| is_background(g.worker))
    }

    /// End `worker`'s waits; whether there was one.
    pub fn stop_worker(&self, worker: WorkerId) -> bool {
        self.drop_groups(|g| g.worker == worker)
    }

    fn drop_groups(&self, which: impl Fn(&Group) -> bool) -> bool {
        let dropped: HashSet<WorkerId> = {
            let mut now = self.now();
            let gone = now.groups.extract_if(.., |g| which(g));
            gone.map(|g| g.worker).collect()
        };
        self.changed.notify_waiters();
        if let Some(hub) = self.hub() {
            for worker in dropped.iter().filter(|w| is_background(**w)) {
                hub.wait_stopped(*worker);
            }
        }
        !dropped.is_empty()
    }

    /// The background tasks that ended but for their download: who, and what
    /// they were asked.
    pub fn waiting(&self) -> Vec<(WorkerId, String)> {
        let now = self.now();
        let waits = |g: &&Group| is_background(g.worker) && g.turn_over && !g.silent && !g.answered;
        let waits = now.groups.iter().filter(waits);
        waits.map(|g| (g.worker, g.request.clone())).collect()
    }

    /// Whether the back desk's browser is still writing something.
    pub fn holds_desk(&self) -> bool {
        let now = self.now();
        now.groups
            .iter()
            .any(|g| is_background(g.worker) && g.ended.is_none())
    }
}

impl Parts {
    /// Tell him when a download or copy is done, by what `host` hears of its
    /// files, and let the assistants wait for one (`wait_for`).
    pub fn with_transfers(mut self, host: TransferHost) -> Self {
        self.transfers = Some(host);
        if let Some(tool) = self.wait_for() {
            self.tools = self.tools.with(tool);
        }
        self
    }

    /// The `wait_for` tool, where the app hears of a download's end and tells
    /// him (`background.tell_when_done`).
    pub(crate) fn wait_for(&self) -> Option<Arc<dyn Tool>> {
        let host = self.transfers.as_ref()?;
        self.background.tell_when_done.then(|| {
            Arc::new(cc_tools::wait::WaitFor {
                watcher: host.watcher.clone(),
                home: host.home.clone(),
                downloads: host.folders.clone(),
                waits: self.waits.clone(),
                rules: host.rules(&self.background),
            }) as Arc<dyn Tool>
        })
    }
}
