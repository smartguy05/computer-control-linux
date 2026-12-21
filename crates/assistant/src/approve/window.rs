//! When an answer may start (SPEC §4.4 rule 3): only audio after the question's
//! playback ended plus [`GUARD`] counts. The microphone keeps running while the
//! assistant speaks, so its subscription fills with the assistant's own voice
//! (and the TV); [`discard_until`] throws all of that away, and [`Onset`] makes
//! sure speech already going on when the window opens is not taken as the start
//! of an answer.
//!
//! Times are `tokio::time::Instant`, so tests can pause the clock.

use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{Duration, Instant};

/// How long after the question's playback ends before an answer may start.
pub const GUARD: Duration = Duration::from_millis(300);

/// Frames (20 ms each) without voice an answer must follow, once the window is
/// open, before its speech counts as starting: 100 ms.
pub const QUIET_FRAMES: usize = 5;

/// When answers may start, for a question whose playback ended at `played`.
pub fn opens_at(played: Instant) -> Instant {
    played + GUARD
}

/// Whether audio captured at `captured` may be part of an answer to a question
/// whose window opens at `opens`.
pub fn admits(opens: Instant, captured: Instant) -> bool {
    captured >= opens
}

/// Throw away every chunk in `chunks` until `opens`: what queued while the
/// assistant spoke, and what arrives during the guard. Returns at `opens` (at
/// once if it has passed, after draining what is queued) with the number of
/// chunks thrown away. The subscription stays open, so audio after `opens` is
/// kept for the answer.
pub async fn discard_until(chunks: &mut UnboundedReceiver<Vec<i16>>, opens: Instant) -> usize {
    let mut thrown = 0;
    loop {
        tokio::select! {
            biased;
            () = tokio::time::sleep_until(opens) => break,
            chunk = chunks.recv() => match chunk {
                Some(_) => thrown += 1,
                // The microphone closed: the caller finds out when it reads.
                None => return thrown,
            },
        }
    }
    // What queued up to the moment the window opened was captured before it.
    while chunks.try_recv().is_ok() {
        thrown += 1;
    }
    thrown
}

/// Decides, frame by frame once the window is open, whether an answer may start
/// here. Speech counts as starting only after at least [`QUIET_FRAMES`] frames
/// without voice since the window opened, so a sentence already going on (the
/// assistant's echo, a TV) is never the start of an answer.
#[derive(Debug, Default)]
pub struct Onset {
    quiet: usize,
}

impl Onset {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one frame (`voiced`: the VAD hears speech in it). True on the frame
    /// where an answer may start.
    pub fn push(&mut self, voiced: bool) -> bool {
        if voiced {
            let starts = self.quiet >= QUIET_FRAMES;
            self.quiet = 0;
            starts
        } else {
            self.quiet = self.quiet.saturating_add(1);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    #[test]
    fn the_window_opens_300_ms_after_playback_ends() {
        let played = Instant::now();
        assert_eq!(opens_at(played), played + Duration::from_millis(300));
        assert_eq!(GUARD, Duration::from_millis(300));
    }

    #[test]
    fn only_audio_from_the_open_window_is_admitted() {
        let played = Instant::now();
        let opens = opens_at(played);
        assert!(!admits(opens, played), "captured while the question played");
        assert!(
            !admits(opens, played + Duration::from_millis(299)),
            "in the guard"
        );
        assert!(admits(opens, opens));
        assert!(admits(opens, opens + Duration::from_secs(3)));
    }

    /// A chunk tagged with the millisecond (from `start`) it was captured at.
    fn tagged(ms: u64) -> Vec<i16> {
        vec![ms as i16; 320]
    }

    #[tokio::test(start_paused = true)]
    async fn audio_queued_during_playback_and_the_guard_is_thrown_away() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let start = Instant::now();
        // The question played for 1 s: all of it queued in the subscription.
        for ms in (0..1000).step_by(20) {
            tx.send(tagged(ms)).unwrap();
        }
        tokio::time::advance(Duration::from_millis(1000)).await;
        let played = Instant::now();
        // The microphone goes on: a chunk every 20 ms from the end of playback.
        let feeder = tokio::spawn(async move {
            for ms in (1000..2000).step_by(20) {
                tokio::time::sleep_until(start + Duration::from_millis(ms)).await;
                if tx.send(tagged(ms)).is_err() {
                    break;
                }
            }
        });
        let thrown = discard_until(&mut rx, opens_at(played)).await;
        assert_eq!(
            Instant::now(),
            played + GUARD,
            "returns when the window opens"
        );
        assert!(
            thrown >= 50 + 14,
            "playback and guard audio discarded: {thrown}"
        );
        let first = rx.recv().await.expect("audio after the window opens");
        assert!(
            first[0] >= 1300,
            "the first kept chunk is from the open window: {}",
            first[0]
        );
        feeder.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn a_window_already_open_only_drains_what_is_queued() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        for ms in [0, 20, 40] {
            tx.send(tagged(ms)).unwrap();
        }
        let before = Instant::now();
        let opens = before - Duration::from_millis(10);
        assert_eq!(discard_until(&mut rx, opens).await, 3);
        assert_eq!(Instant::now(), before, "no waiting");
        tx.send(tagged(60)).unwrap();
        assert_eq!(rx.recv().await.unwrap()[0], 60, "later audio is kept");
    }

    #[test]
    fn speech_going_on_when_the_window_opens_is_not_an_answer() {
        let mut onset = Onset::new();
        assert!(
            (0..200).all(|_| !onset.push(true)),
            "a sentence that never pauses never starts an answer"
        );
    }

    #[test]
    fn an_answer_starts_after_a_short_quiet() {
        let mut onset = Onset::new();
        for _ in 0..QUIET_FRAMES {
            assert!(!onset.push(false));
        }
        assert!(onset.push(true), "speech after the quiet starts the answer");

        let mut onset = Onset::new();
        assert!(!onset.push(true), "echo at the start");
        for _ in 0..QUIET_FRAMES - 1 {
            assert!(!onset.push(false));
        }
        assert!(!onset.push(true), "too short a pause");
        for _ in 0..QUIET_FRAMES {
            assert!(!onset.push(false));
        }
        assert!(onset.push(true));
    }
}
