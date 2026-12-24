//! A task a turn hands over begins only once that turn has told it: the tool
//! starts the task and says so a moment later, and in between another thread
//! could run the whole task, whose end he would then hear before its start.
//!
//! [`Telling`] is held by the turn from before the tool runs until its output
//! is sent; the tasks handed over meanwhile (and only those) wait for it with
//! [`Told`]. It lets go of them when dropped, so also after a Stop or an error.

use crate::event::WorkerId;
use std::future::Future;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

#[derive(Clone)]
struct Now {
    /// The tasks handed over so far.
    tasks: Arc<Mutex<Vec<WorkerId>>>,
    /// Closed once the turn has told them.
    told: watch::Receiver<()>,
}

tokio::task_local! {
    static NOW: Now;
}

/// A turn that runs a tool, until it has sent the tool's output.
pub(crate) struct Telling {
    now: Now,
    _until: watch::Sender<()>,
}

impl Telling {
    pub(crate) fn begin() -> Self {
        let (until, told) = watch::channel(());
        Self {
            now: Now {
                tasks: Arc::default(),
                told,
            },
            _until: until,
        }
    }

    /// Run the tool: what it hands over from its own task waits for `self`'s end.
    pub(crate) async fn during<T>(&self, tool: impl Future<Output = T>) -> T {
        NOW.scope(self.now.clone(), tool).await
    }

    /// The tasks the tool handed over.
    pub(crate) fn tasks(&self) -> Vec<WorkerId> {
        self.now.tasks.lock().unwrap().clone()
    }
}

/// What a new task waits for before it begins.
pub(super) struct Told(Option<watch::Receiver<()>>);

impl Told {
    /// For the task `id`, submitted now: nothing outside a turn's tool.
    pub(super) fn of(id: WorkerId) -> Self {
        Self(
            NOW.try_with(|now| {
                now.tasks.lock().unwrap().push(id);
                now.told.clone()
            })
            .ok(),
        )
    }

    pub(super) async fn wait(self) {
        if let Some(mut told) = self.0 {
            while told.changed().await.is_ok() {}
        }
    }
}
