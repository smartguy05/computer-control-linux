//! Background tasks on the back desk, from the daemon's side: the task's
//! lifecycle, hand-off delivery (card, voice, report, notification), the card
//! buttons, "show me" / "stop the background task", and the peek window.

pub mod handoff;
mod place;
mod terminal;

use crate::{BackHost, Notifier, UiEvent};
use cc_core::AgentEvent;
use cc_core::traits::AppLauncher;
use cc_core::workers::{Coordinator, is_background};
use cc_tools::handoff::{HandOff, HandOffSink};
use handoff::{Choice, HANDOFF_BASE, HandOffs};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;

pub use handoff::{is_show_me, is_stop_background};
pub use place::TaskPlace;
pub use terminal::ask;

/// Shared by the background agent's hand-off tool, the event fan-out and the
/// command loop.
pub struct Hub {
    /// The back desk: the tasks' desktop, its lifecycle and the peek view.
    pub back: BackHost,
    /// Opens "show me" pages and reports on the user's own screen.
    launcher: Arc<dyn AppLauncher>,
    /// Carries hand-offs when the overlay has no cards.
    notifier: Option<Arc<dyn Notifier>>,
    handoffs: HandOffs,
    ui: async_channel::Sender<UiEvent>,
    output_dir: PathBuf,
    /// The overlay shows cards (v3); otherwise hand-offs become notifications.
    cards: bool,
    coordinator: OnceLock<Weak<Coordinator>>,
    /// Where the task's steps happen, for its approval cards and questions.
    pub place: Arc<TaskPlace>,
    /// His own folders and where a task's downloads land
    /// (`result::download_dirs`).
    files: std::sync::Mutex<(Option<PathBuf>, Vec<PathBuf>)>,
}

impl Hub {
    /// `launcher` opens "show me" pages on the user's own screen; `notifier`
    /// carries hand-offs when the overlay has no cards (`cards` false).
    pub fn new(
        back: BackHost,
        launcher: Arc<dyn AppLauncher>,
        notifier: Option<Arc<dyn Notifier>>,
        ui: async_channel::Sender<UiEvent>,
        output_dir: PathBuf,
        cards: bool,
    ) -> Arc<Self> {
        Arc::new(Self {
            place: Arc::new(TaskPlace::new(back.desk.clone())),
            back,
            launcher,
            notifier,
            handoffs: HandOffs::default(),
            ui,
            output_dir,
            cards,
            coordinator: OnceLock::new(),
            files: std::sync::Mutex::new((
                cc_core::home::home_dir(),
                cc_tools::handoff::result::download_dirs(),
            )),
        })
    }

    /// Connect the coordinator (built after the hub, since its agents need the sink).
    pub fn attach(&self, c: &Arc<Coordinator>) {
        let _ = self.coordinator.set(Arc::downgrade(c));
    }

    fn coordinator(&self) -> Option<Arc<Coordinator>> {
        self.coordinator.get()?.upgrade()
    }

    /// For the `hand_off` tool: runs before the task's reply is sent.
    pub fn sink(self: &Arc<Self>) -> HandOffSink {
        let hub = Arc::downgrade(self);
        Arc::new(move |h: HandOff| {
            if let Some(hub) = hub.upgrade() {
                hub.deliver(h);
            }
        })
    }

    fn deliver(self: &Arc<Self>, mut h: HandOff) {
        // A file it downloaded without saying so: the newest finished one
        // since the task began.
        let (home, dirs) = self.files.lock().unwrap().clone();
        if h.file.is_none()
            && let (Some(since), Some(home)) = (self.handoffs.began(), &home)
        {
            h.file = cc_tools::handoff::result::newest_since(&dirs, since, home);
        }
        let (id, buttons) = self.handoffs.deliver(&h, &self.output_dir);
        let title = format!("Done: {}", h.title);
        let _ = self.ui.try_send(UiEvent::HandOff {
            id,
            title: title.clone(),
            summary: h.summary.clone(),
            buttons: buttons.clone(),
        });
        if !self.cards
            && let Some(notifier) = self.notifier.clone()
        {
            let hub = self.clone();
            tokio::spawn(async move {
                if let Some(key) = notifier.notify(&title, &h.summary, &buttons).await {
                    hub.card(id, &key).await;
                }
            });
        }
    }

    /// Track background tasks in the agent event stream.
    pub async fn on_event(self: &Arc<Self>, e: &AgentEvent) {
        if !is_background(e.worker()) {
            return;
        }
        self.place.note(e);
        match e {
            AgentEvent::Started { prompt, .. } => {
                self.handoffs.begin(prompt);
                self.back.desk.begin_task().await;
                self.refresh_count(Duration::ZERO);
            }
            // The model ended with "done" instead of hand_off: hand off its answer.
            AgentEvent::Reply { text, .. } if !self.handoffs.handed_off() => {
                let summary = if text.trim().is_empty() {
                    "The background task is finished.".to_string()
                } else {
                    text.clone()
                };
                let h = HandOff {
                    title: summary.chars().take(60).collect(),
                    summary,
                    url: self.back.desk.current_url().await,
                    file: None,
                    findings: vec![],
                    screenshot: self.back.desk.screenshot().await.ok().map(|s| s.jpeg),
                };
                self.deliver(h);
            }
            AgentEvent::Finished { .. } => {
                self.back.desk.finish_task();
                // The coordinator counts the task until just after this event.
                self.refresh_count(Duration::from_millis(100));
            }
            _ => {}
        }
    }

    /// Update the pill's chip after `delay`.
    pub fn refresh_count(self: &Arc<Self>, delay: Duration) {
        let hub = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(delay).await;
            if let Some(c) = hub.coordinator() {
                let _ = hub
                    .ui
                    .send(UiEvent::Background(c.background_pending()))
                    .await;
            }
        });
    }

    /// Whether `id` is a hand-off card (not a confirmation).
    pub fn is_handoff(id: u64) -> bool {
        (HANDOFF_BASE..crate::schedule::CARD_BASE).contains(&id)
    }

    /// A hand-off card's button.
    pub async fn card(self: &Arc<Self>, id: u64, button: &str) {
        match self.handoffs.choose(id, button) {
            Some(Choice::Open(url)) => {
                handoff::open_here(self.launcher.as_ref(), Path::new(&url)).await;
                self.back.desk.release_task().await;
            }
            // Its folder, with the file in it: never the file itself.
            Some(Choice::ShowFile(file)) => {
                self.launcher.focus_next().await;
                let shown = if file.is_file() {
                    self.launcher.show_in_folder(&file).await
                } else {
                    match file.parent().filter(|d| d.is_dir()) {
                        Some(dir) => self.launcher.open(dir).await,
                        None => Err(cc_core::CoreError::Desktop("the file is gone".into())),
                    }
                };
                if let Err(e) = shown {
                    tracing::debug!("{e}");
                }
                self.back.desk.release_task().await;
            }
            Some(Choice::Report(path)) => handoff::open_here(self.launcher.as_ref(), &path).await,
            Some(Choice::Peek) => self.peek().await,
            Some(Choice::Dismiss) => self.back.desk.release_task().await,
            None => {}
        }
    }

    /// Open the live view of the back desk.
    pub async fn peek(&self) {
        let Some(c) = self.coordinator() else { return };
        let link = crate::peek::stream(self.back.peek.clone(), c);
        let _ = self.ui.send(UiEvent::Peek(link)).await;
    }

    /// Whether a hand-off was delivered so recently that "show me" still
    /// answers it.
    pub fn handoff_waiting(&self) -> bool {
        self.handoffs.recent().is_some()
    }

    /// The one short line said as a background task ends ([`handoff::end_line`]):
    /// its summary's first sentence and where its file is.
    pub fn end_line(&self, summary: &str) -> String {
        let home = self.files.lock().unwrap().0.clone();
        handoff::end_line(
            summary,
            self.handoffs.last_file().as_deref(),
            home.as_deref(),
        )
    }

    /// Take `home` as the user's own folders and look for a task's downloads
    /// in `dirs` (tests; by default his home and downloads folders).
    pub fn look_for_files(&self, home: PathBuf, dirs: Vec<PathBuf>) {
        *self.files.lock().unwrap() = (Some(home), dirs);
    }

    /// Requests about background work the daemon answers itself.
    pub fn intercept(self: &Arc<Self>, text: &str) -> Intercepted {
        if is_show_me(text)
            && let Some(id) = self.handoffs.recent()
        {
            return Intercepted::ShowMe(id);
        }
        if is_stop_background(text)
            && self
                .coordinator()
                .is_some_and(|c| c.background_pending() > 0)
        {
            return Intercepted::StopBackground;
        }
        // A new background request changes the chip once it is queued.
        self.refresh_count(Duration::from_millis(50));
        Intercepted::No
    }
}

/// What [`Hub::intercept`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intercepted {
    No,
    /// "Show me": show this hand-off's result.
    ShowMe(u64),
    StopBackground,
}
