//! What the tasks' own steps started to write, for the `wait_for` tool: it
//! waits for nothing else outside his downloads folders. The app that follows
//! the steps [connects](Waits::connect) it.

use cc_core::event::WorkerId;
use cc_core::transfer::Kind;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

/// Longest wait of one turn, all its calls together.
pub const MAX_WAIT: Duration = Duration::from_secs(60 * 60);

/// Where a step of a running task writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    pub kind: Kind,
    /// A typed command does it.
    pub command: bool,
    /// The folders watched for it, canonical.
    pub folders: Vec<PathBuf>,
    /// Only this file or folder in them.
    pub only: Option<PathBuf>,
    /// When the step was planned: older files are not its own.
    pub since: SystemTime,
    /// Something is being written now.
    pub writing: bool,
}

type List = Box<dyn Fn(WorkerId) -> Vec<Started> + Send + Sync>;

/// Shared by the tool and the app.
#[derive(Clone, Default)]
pub struct Waits(Arc<Inner>);

#[derive(Default)]
struct Inner {
    list: OnceLock<List>,
    /// How long each running turn has waited.
    spent: Mutex<HashMap<WorkerId, Duration>>,
}

impl Waits {
    /// Ask `list` what an assistant's steps started. Set once.
    pub fn connect(&self, list: impl Fn(WorkerId) -> Vec<Started> + Send + Sync + 'static) {
        let _ = self.0.list.set(Box::new(list));
    }

    /// `worker`'s turn begins or ends: it has not waited yet.
    pub fn new_turn(&self, worker: WorkerId) {
        self.spent().remove(&worker);
    }

    pub(super) fn started(&self, worker: WorkerId) -> Vec<Started> {
        self.0.list.get().map_or_else(Vec::new, |list| list(worker))
    }

    /// How long `worker`'s turn may still wait.
    pub(super) fn left(&self, worker: WorkerId) -> Duration {
        let spent = self.spent().get(&worker).copied().unwrap_or_default();
        MAX_WAIT.saturating_sub(spent)
    }

    pub(super) fn spend(&self, worker: WorkerId, time: Duration) {
        *self.spent().entry(worker).or_default() += time;
    }

    fn spent(&self) -> std::sync::MutexGuard<'_, HashMap<WorkerId, Duration>> {
        self.0.spent.lock().unwrap_or_else(|e| e.into_inner())
    }
}
