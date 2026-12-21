//! Who has the microphone. One `MicHub` feeds both the hands-free loop
//! (`voice/listen.rs`) and a spoken approval. While a question is open the
//! [`Floor`] is open: the hands-free loop resets its wake detector and skips
//! follow-ups (as it does while the Talk button records), and the session's
//! interceptor holds back anything submitted, so an answer is never also a
//! new command. A wake word + "stop" during the question is an answer the
//! approval itself hears (`interpret` gives Stop); the Stop key always works.

use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

/// Shared between the [`VoiceConfirmer`](super::VoiceConfirmer), the voice and
/// the session interceptor. Cheap to clone; clones share the state.
#[derive(Debug, Clone, Default)]
pub struct Floor(Arc<AtomicUsize>);

/// The floor is held open while this lives (one per open question; questions
/// may overlap).
#[derive(Debug)]
pub struct Open(#[expect(dead_code, reason = "a stub: Drop will read it")] Floor);

impl Floor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Open the floor until the returned guard is dropped (also when the
    /// question's future is dropped because the card answered first).
    pub fn open(&self) -> Open {
        todo!("Floor::open")
    }

    /// Whether a spoken question is open now.
    pub fn is_open(&self) -> bool {
        let _ = &self.0;
        todo!("Floor::is_open")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floor_is_open_while_any_question_is() {
        let floor = Floor::new();
        assert!(!floor.is_open());
        let first = floor.open();
        let shared = floor.clone();
        assert!(shared.is_open(), "clones share the state");
        let second = shared.open();
        drop(first);
        assert!(floor.is_open(), "another question is still open");
        drop(second);
        assert!(!floor.is_open());
    }

    #[tokio::test]
    async fn a_dropped_question_closes_the_floor() {
        let floor = Floor::new();
        let f = floor.clone();
        let asking = tokio::spawn(async move {
            let _open = f.open();
            std::future::pending::<()>().await;
        });
        tokio::task::yield_now().await;
        while !floor.is_open() {
            tokio::task::yield_now().await;
        }
        asking.abort();
        let _ = asking.await;
        assert!(
            !floor.is_open(),
            "an aborted question must not keep the microphone"
        );
    }
}
