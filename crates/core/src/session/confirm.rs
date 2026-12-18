//! Asking the user before an input action runs.

use crate::action::Action;
use crate::event::WorkerId;
use async_trait::async_trait;

/// The user's answer to a proposed input action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Run,
    Skip,
    Stop,
}

/// Something that can ask the user (the GTK panel, the CLI prompt, tests).
#[async_trait]
pub trait Confirmer: Send + Sync {
    async fn confirm(&self, worker: WorkerId, action: &Action) -> Decision;

    /// A step that is hard to undo, under `confirm = "risky"`. A UI may show a
    /// countdown that runs it unless cancelled; the default asks like [`confirm`].
    ///
    /// [`confirm`]: Confirmer::confirm
    async fn review(&self, worker: WorkerId, action: &Action, _reason: &str) -> Decision {
        self.confirm(worker, action).await
    }

    /// The assistant needs an app the user has hidden (`app` is its name). True
    /// shows it for this request. Only the user answers this, never the model; the
    /// default keeps it hidden.
    async fn reveal(&self, _worker: WorkerId, _app: &str) -> bool {
        false
    }
}

/// Approves everything. Only used when `confirm_each_step` is off, and in tests.
pub struct AutoConfirm;

#[async_trait]
impl Confirmer for AutoConfirm {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        Decision::Run
    }
}
