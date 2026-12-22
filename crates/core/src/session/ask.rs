//! One model call for a step, streaming the primary assistant's `done` answer as it is
//! written (`AgentEvent::ReplyDelta`), so speech and captions start early.

use super::Agent;
use super::turn::Turn;
use crate::action::DoneMessage;
use crate::error::{CoreError, Result};
use crate::event::AgentEvent;
use crate::traits::StepRequest;
use std::time::Instant;

/// The model's raw reply, and whether part of it was already sent as `ReplyDelta`s.
pub(super) struct Asked {
    pub(super) raw: Result<String>,
    pub(super) streamed: bool,
}

impl Agent {
    /// Whether this turn's answers stream: the primary assistant's (worker 0),
    /// with the setting on. Extra and background assistants answer whole, so two
    /// answers never stream into the same voice and caption at once.
    fn streams(&self, turn: &Turn<'_>) -> bool {
        self.settings.stream && !self.settings.background && turn.worker == 0
    }

    /// The step's model call. A stop ends it at once (`CoreError::Cancelled`):
    /// the answer of a turn being stopped is not waited for, so the next one
    /// (a carried-on command) starts without it, and nothing of it streams.
    pub(super) async fn ask(&self, turn: &Turn<'_>, request: &StepRequest) -> Asked {
        let stopped = async {
            turn.cancel.cancelled().await;
            Err(CoreError::Cancelled)
        };
        if !self.streams(turn) {
            let raw = tokio::select! {
                raw = self.model.complete(request) => raw,
                stop = stopped => stop,
            };
            return Asked {
                raw,
                streamed: false,
            };
        }
        let mut reader = DoneMessage::new();
        let started = Instant::now();
        let mut first = None;
        let mut sent = false;
        let raw = {
            let mut on_text = |piece: &str| {
                let text = reader.push(piece);
                // A turn being stopped says nothing more.
                if !text.is_empty() && !turn.cancel.is_cancelled() {
                    sent = true;
                    first.get_or_insert_with(|| started.elapsed());
                    turn.emit(AgentEvent::ReplyDelta {
                        worker: turn.worker,
                        text,
                    });
                }
            };
            tokio::select! {
                raw = self.model.complete_streaming(request, &mut on_text) => raw,
                stop = stopped => stop,
            }
        };
        if let Some(after) = first {
            tracing::info!("answer began {} ms into the model call", after.as_millis());
        }
        Asked {
            raw,
            streamed: sent,
        }
    }
}
