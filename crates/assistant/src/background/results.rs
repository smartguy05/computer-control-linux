//! A task's result: its card now, or once its download is over, and the
//! back desk's browser kept open until then.

use super::Hub;
use super::handoff::Task;
use crate::UiEvent;
use crate::transfers::{Transfers, words};
use cc_core::event::WorkerId;
use cc_core::home::HisFolders;
use cc_core::transfer::{Ended, How};
use cc_core::workers::{BackgroundTask, stops_the_background};
use cc_tools::handoff::{HandOff, result};
use std::sync::Arc;
use std::time::Duration;

impl Hub {
    /// Follow the downloads of its tasks with `transfers`.
    pub(crate) fn follow_downloads(self: &Arc<Self>, transfers: Arc<Transfers>) {
        transfers.attach(self);
        if let Some(home) = transfers.home() {
            self.look_for_files(home, transfers.folders());
        }
        let _ = self.transfers.set(transfers);
    }

    /// The current task hands off. With downloads followed its card comes with
    /// the event that tells of it ([`handed`](Self::handed)): only then are all
    /// its steps known here.
    pub(super) fn deliver(self: &Arc<Self>, h: HandOff) {
        if self.transfers.get().is_some() {
            self.downloads.deliver(h);
        } else {
            self.show_result(h, self.handoffs.task());
        }
    }

    /// `worker`'s hand-off was told: its card comes now, or once its download
    /// is over.
    pub(super) fn handed(self: &Arc<Self>, worker: WorkerId) {
        let (Some(h), Some(transfers)) = (self.downloads.delivered(), self.transfers.get()) else {
            return;
        };
        let task = self.handoffs.task();
        self.handoffs.handed_off_later();
        match transfers.standing(worker) {
            Some(None) => self.downloads.hold(worker, h, task),
            Some(Some(ended))
                if ended.how != How::Nothing || words::says_unfinished(&h.summary) =>
            {
                self.show_ended(h, task, &ended, None);
            }
            _ => {
                // Its browser may write something its steps did not name.
                let dirs = self.files.lock().unwrap().1.clone();
                if let Some(since) = self.handoffs.began()
                    && !result::partial_since(&dirs, since).is_empty()
                {
                    transfers.keep_open(worker, dirs, since);
                }
                self.show_result(h, task);
            }
        }
    }

    /// The card of a hand-off with nothing under way.
    pub(super) fn show_result(self: &Arc<Self>, mut h: HandOff, task: Option<Task>) {
        let (home, dirs) = self.files.lock().unwrap().clone();
        // Its own steps downloaded something: a file in his downloads folder
        // may be its result (else it is his own, never the task's).
        if h.file.is_none()
            && self.downloads.downloaded()
            && let (Some(since), Some(home)) = (self.handoffs.began(), &home)
        {
            h.file = result::newest_since(&dirs, since, home);
        }
        let title = format!("Done: {}", h.title);
        self.show_card(title, h, task, true);
    }

    /// The card of a task whose download `ended`. The notification was shown
    /// with that end. `line`: what is said of it.
    pub(super) fn show_ended(
        self: &Arc<Self>,
        mut h: HandOff,
        task: Option<Task>,
        ended: &Ended,
        line: Option<&str>,
    ) {
        let (home, dirs) = self.files.lock().unwrap().clone();
        let his = HisFolders::new(home.as_deref(), &dirs);
        let done = ended.how == How::Finished;
        if done {
            let file = ended.files.first();
            h.file = file.and_then(|f| result::checked_file(&f.to_string_lossy(), &his));
        }
        // Its own words were written before the end.
        if !done || words::says_unfinished(&h.summary) {
            h.summary = line.map_or_else(|| words::spoken(ended, None), str::to_string);
        }
        let title = if done {
            format!("Done: {}", h.title)
        } else {
            words::notice(ended, &his).title
        };
        self.show_card(title, h, task, false);
    }

    /// `worker`'s download is over (`None`: there was none, or it is not to be
    /// told). Shows the card that waited for it; whether there was one.
    pub(crate) fn download_over(
        self: &Arc<Self>,
        worker: WorkerId,
        ended: Option<&Ended>,
        line: &str,
    ) -> bool {
        let held = self.downloads.release(worker);
        let card = held.is_some();
        match (held, ended) {
            (Some((h, task)), Some(ended)) => self.show_ended(h, task, ended, Some(line)),
            (Some((h, task)), None) => self.show_result(h, task),
            (None, _) => {}
        }
        self.let_go();
        card
    }

    /// The wait for `worker`'s download was stopped: nothing more of it.
    pub(crate) fn wait_stopped(self: &Arc<Self>, worker: WorkerId) {
        self.downloads.release(worker);
        self.let_go();
    }

    /// Nothing is written any more: the ended task's windows stay to peek at,
    /// until a card, the next task or the idle stop lets them go.
    pub(super) fn let_go(self: &Arc<Self>) {
        if !self.is_writing() && self.downloads.take_finished() {
            self.back.desk.finish_task();
        }
        self.refresh_count(Duration::ZERO);
    }

    /// Whether the back desk's browser still writes a download: it is never
    /// closed or restarted then.
    pub(super) fn is_writing(&self) -> bool {
        self.transfers.get().is_some_and(|t| t.holds_desk())
    }

    /// The card of `task`'s hand-off, or (with `notify`, while no cards are
    /// shown) its notification.
    pub(super) fn show_card(
        self: &Arc<Self>,
        title: String,
        h: HandOff,
        task: Option<Task>,
        notify: bool,
    ) {
        let (id, buttons) = self
            .handoffs
            .deliver_for(task.as_ref(), &h, &self.output_dir);
        let _ = self.ui.try_send(UiEvent::HandOff {
            id,
            title: title.clone(),
            summary: h.summary.clone(),
            buttons: buttons.clone(),
        });
        let notifier = self.notifier.clone().filter(|n| notify && n.wanted());
        if let Some(notifier) = notifier {
            let hub = self.clone();
            tokio::spawn(async move {
                if let Some(key) = notifier.notify(&title, &h.summary, &buttons).await {
                    // An overlay that came meanwhile shows its card too.
                    let _ = hub.ui.try_send(UiEvent::DismissCard(id));
                    hub.card(id, &key).await;
                }
            });
        }
    }

    /// Whether `text` is, whole, words to end every background task there is, one
    /// that only waits for its download too.
    pub(crate) fn stops_background(&self, text: &str) -> bool {
        let mut tasks = self
            .coordinator()
            .map_or_else(Vec::new, |c| c.background_tasks());
        tasks.extend(self.waits());
        let requests: Vec<&str> = tasks.iter().map(|t| t.request.as_str()).collect();
        !requests.is_empty() && stops_the_background(text, &requests)
    }

    /// The tasks that ended but for their download.
    pub(crate) fn waits(&self) -> Vec<BackgroundTask> {
        let waits = self.transfers.get().map_or_else(Vec::new, |t| t.waiting());
        let task = |(worker, request)| BackgroundTask {
            worker,
            request,
            waits: false,
        };
        waits.into_iter().map(task).collect()
    }

    /// End the wait for `worker`'s download; whether there was one.
    pub(crate) fn stop_wait(&self, worker: WorkerId) -> bool {
        self.transfers.get().is_some_and(|t| t.stop_worker(worker))
    }

    /// End the waits for background tasks' downloads.
    pub(crate) fn stop_waits(&self) {
        if let Some(t) = self.transfers.get() {
            t.stop_background();
        }
    }
}
