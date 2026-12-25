//! `wait_for`: wait until a file is whole or a folder's download or copy is
//! over, for a step that needs it ("check its checksum when it is there").
//! For telling the user no step has to wait: the app does that by itself.
//!
//! It only watches names and sizes (`cc_core::traits::FolderWatcher`), and
//! only what the task's own steps started or his downloads folders ([`goal`]).
//! What does not begin to come is not waited for long, and one turn waits
//! [`MAX_WAIT`] at most. A file's name is untrusted (it can come from a web
//! page): the answer names only what the model named itself.

mod drives;
mod goal;
mod private;
mod started;

pub use private::is_a_programs;
pub use started::{MAX_WAIT, Started, Waits};

use async_trait::async_trait;
use cc_core::event::WorkerId;
use cc_core::home::{HisFolders, is_local};
use cc_core::traits::{FolderWatcher, Tool, ToolOutput};
use cc_core::transfer::{Ended, Rules, State, WAIT_FOR_TOOL};
use cc_core::workers::Asked;
use cc_core::{CoreError, Result};
use goal::Goal;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;

/// Longest wait of one call, in minutes.
pub const MAX_MINUTES: u64 = 60;
/// Without `minutes`.
pub const DEFAULT_MINUTES: u64 = 10;
/// How often a wait for something that has not begun looks whether anything of
/// the task is still being written.
const LOOK: Duration = Duration::from_secs(10);
/// The one refusal, whether or not something is there.
const NOT_YOURS: &str = "only what a step of yours began to write (into the folder it named), or the user's downloads folder";

pub struct WaitFor {
    pub watcher: Arc<dyn FolderWatcher>,
    pub home: Option<PathBuf>,
    /// His downloads folders.
    pub downloads: Vec<PathBuf>,
    /// What the tasks' steps started, and how long their turns waited.
    pub waits: Waits,
    pub rules: Rules,
}

/// Whether `path` may be looked at: it is named fully, and not on another
/// computer unless that is where a folder of `his` is.
fn is_whole(path: &Path, his: &HisFolders) -> bool {
    let named = path.is_absolute() && !path.components().any(|c| c == Component::ParentDir);
    named && (is_local(path) || his.hold(path))
}

/// `path` (from `HisFolders::at` or `as_written`) as a folder that may be
/// watched: it exists, lies in one of `his` or on a drive (`/media`,
/// `/run/media`, `/mnt`; on Windows another letter), and is neither the app's
/// settings nor [another program's](is_a_programs). `None` otherwise.
pub fn checked_folder(path: &Path, his: &HisFolders) -> Option<PathBuf> {
    if !is_whole(path, his) {
        return None;
    }
    let real = path.canonicalize().ok().filter(|p| p.is_dir())?;
    let on_a_drive = || his.home().is_some_and(|h| drives::is_on_one(&real, h));
    let may = his.hold(&real) || on_a_drive();
    let private = || cc_core::settings::guard::is_private_path(&real) || is_a_programs(&real, his);
    (may && !private()).then_some(real)
}

fn failed(why: impl std::fmt::Display) -> CoreError {
    CoreError::tool(WAIT_FOR_TOOL, why.to_string())
}

/// Counts the wait, also one that is dropped (a Stop).
struct Clock<'a> {
    waits: &'a Waits,
    worker: WorkerId,
    began: Instant,
}

impl Drop for Clock<'_> {
    fn drop(&mut self) {
        self.waits.spend(self.worker, self.began.elapsed());
    }
}

impl WaitFor {
    async fn ended(&self, goal: &Goal, worker: WorkerId, limit: Duration) -> Result<Ended> {
        let now = || Instant::now().into_std();
        let began = now();
        let (watcher, folders) = (self.watcher.clone(), goal.folders.clone());
        let mut watch = tokio::task::spawn_blocking(move || watcher.watch(&folders))
            .await
            .map_err(failed)??;
        let rules = Rules {
            appear: limit,
            cap: limit,
            ..self.rules
        };
        let mut tracker = goal.track(std::mem::take(&mut watch.there), rules, began);
        let patient = began + self.rules.appear.min(limit);
        loop {
            let free = goal
                .folders
                .first()
                .and_then(|f| self.watcher.free_space(f));
            let state = tracker.check(now(), free);
            let mut next = tracker.next_check().unwrap_or(began + limit);
            match state {
                State::Over(ended) => return Ok(ended),
                // It may come under another name, or not at all.
                State::Waiting if now() < patient => next = next.min(patient),
                State::Waiting if self.waits.started(worker).iter().any(|s| s.writing) => {
                    next = next.min(now() + LOOK);
                }
                State::Waiting => {
                    tracker.hurry(now());
                    let State::Over(ended) = tracker.check(now(), free) else {
                        continue;
                    };
                    return Ok(ended);
                }
                State::UnderWay => {}
            }
            tokio::select! {
                event = watch.events.recv() => {
                    let event = event
                        .ok_or_else(|| failed("the folder can no longer be watched"))?;
                    for event in goal.told(event, &tracker) {
                        tracker.on(&event, now());
                    }
                }
                () = tokio::time::sleep_until(Instant::from_std(next)) => {}
            }
        }
    }
}

#[async_trait]
impl Tool for WaitFor {
    fn name(&self) -> &'static str {
        WAIT_FOR_TOOL
    }
    fn usage(&self) -> &'static str {
        r#"wait until a file is completely there, or until the download or copy into a folder is over, when your next step needs it (the app itself tells the user when a download or copy is done: never wait only for that). Only what a step of yours started, or the downloads folder. args: {"file":"~/Downloads/x.iso"} or {"folder":"~/Backup"}, optional "minutes":10"#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        self.run_for(args, &Asked::default()).await
    }
    async fn run_for(&self, args: serde_json::Value, asked: &Asked) -> Result<ToolOutput> {
        let worker = asked.worker;
        let home = self
            .home
            .as_deref()
            .ok_or_else(|| failed("there is no home folder"))?;
        let goal = Goal::of(&args, home, &self.downloads, self.waits.started(worker))?;
        let minutes = args["minutes"]
            .as_u64()
            .unwrap_or(DEFAULT_MINUTES)
            .clamp(1, MAX_MINUTES);
        let limit = Duration::from_secs(minutes * 60).min(self.waits.left(worker));
        if limit.is_zero() {
            return Err(failed(
                "you have waited long enough: end your turn, the app tells the user when it is done",
            ));
        }
        let clock = Clock {
            waits: &self.waits,
            worker,
            began: Instant::now(),
        };
        let ended = self.ended(&goal, worker, limit).await?;
        drop(clock);
        Ok(ToolOutput {
            message: goal.answer(&args, &ended, limit.as_secs().div_ceil(60)),
            ..ToolOutput::default()
        })
    }
}
