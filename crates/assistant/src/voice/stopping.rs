//! One Stop for the whole voice ([`Voice::stop`]): what is being said, and any
//! listening but the wake word's. The hands-free loop awaits its recordings,
//! their transcription and the checks after them itself, so nothing outside
//! can abort them: each runs in [`Voice::until_stopped`], which lets go of it
//! at the Stop (the floor's signal, as for a spoken question) and leaves the
//! loop free for the wake word. What it heard is submitted only through
//! [`Voice::unless_stopped`], so a transcript that is ready just as he presses
//! Stop starts nothing.

use super::{Task, Voice, carry_on};
use crate::VoiceState;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

/// What [`Voice::stop`] ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Silenced {
    /// A line being said, or waiting to be.
    pub speech: bool,
    /// Any listening but for the wake word (`session::stop::Ended::listening`).
    pub listening: bool,
}

/// The Stops so far, and the listening going on.
#[derive(Debug, Default)]
pub(super) struct Stopping {
    /// Counts the Stops, only with `submitting` held. Read without it: who
    /// decides on a line (`order.rs`) must not wait for a submission, which
    /// may wait for that decision to say a line of its own.
    count: AtomicU64,
    /// Held while what was heard is submitted: that is either before the
    /// Stop, which then ends it, or never.
    submitting: std::sync::Mutex<()>,
    /// The count as the present listening began.
    since: AtomicU64,
    /// Listenings going on ([`Voice::until_stopped`]).
    listening: AtomicUsize,
}

/// One listening, while it lives.
struct Going<'a>(&'a AtomicUsize);

impl Drop for Going<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Voice {
    /// Stop listening, speaking, any spoken question, any live session and the
    /// "still working" timer. Hands-free stays armed. Says what it ended.
    pub fn stop(&self) -> Silenced {
        let ended = Silenced {
            // A line holds the queue also while it waits for him to finish.
            speech: self.is_speaking() || self.queue.try_lock().is_err(),
            listening: self.listens(),
        };
        {
            let _none = self.stopping.submitting.lock().unwrap();
            self.stopping.count.fetch_add(1, Ordering::SeqCst);
            // First, so a question cut off by the interruption below ends as
            // stopped, not as unheard.
            self.floor.stop();
        }
        self.interrupt_speech();
        let mut task = self.task.lock().unwrap();
        if let Task::Listening(h) | Task::Live(h) = &*task {
            h.abort();
        }
        *task = Task::Idle;
        *self.follow_up_until.lock().unwrap() = None;
        // Stopped: what he says next is a new command, never joined to it.
        self.carry.lock().unwrap().close(carry_on::Closed::Over);
        // A stopped turn may still wait for its model reply: never "Still
        // working on it." after the stopped tone.
        if let Some(timer) = self.working.lock().unwrap().take() {
            timer.abort();
        }
        self.clock.dropped();
        self.state(self.rest_state());
        ended
    }

    /// The resting state now, as the pill should show it after a Stop.
    pub(crate) fn resting(&self) -> VoiceState {
        self.rest_state()
    }

    /// Whether anything but the wake word is listened for now: a recording,
    /// what follows it, or an open window that needs no wake word.
    fn listens(&self) -> bool {
        self.stopping.listening.load(Ordering::SeqCst) > 0
            || self.button_listening()
            || self.floor.is_open()
            || self.in_follow_up()
            || self.carry.lock().unwrap().is_open(Instant::now())
    }

    /// How often he has stopped: a line asked for before a Stop is not said
    /// after it (`session::events`).
    pub(crate) fn stops(&self) -> u64 {
        self.stopping.count.load(Ordering::SeqCst)
    }

    /// `listening`'s end, or `None` as soon as he stops: then it is dropped
    /// where it is, and the resting state is shown.
    pub(super) async fn until_stopped<T>(&self, listening: impl Future<Output = T>) -> Option<T> {
        let mut stops = {
            let _none = self.stopping.submitting.lock().unwrap();
            self.stopping.since.store(self.stops(), Ordering::SeqCst);
            self.floor.stops()
        };
        let done = {
            self.stopping.listening.fetch_add(1, Ordering::SeqCst);
            let _going = Going(&self.stopping.listening);
            tokio::select! {
                biased;
                () = stops.stopped() => None,
                done = listening => Some(done),
            }
        };
        if done.is_none() {
            self.clock.dropped();
            // It may have shown its own state in the moment of the Stop.
            let stale = matches!(
                *self.shown.lock().unwrap(),
                VoiceState::Listening | VoiceState::Thinking
            );
            if stale && !self.button_listening() {
                self.state(self.rest_state());
            }
        }
        done
    }

    /// `submit` (what was heard becomes a request, shown and marked by its
    /// tone), unless he stopped since the listening began. It must not wait.
    pub(super) fn unless_stopped<T>(&self, submit: impl FnOnce() -> T) -> Option<T> {
        let _submitting = self.stopping.submitting.lock().unwrap();
        (self.stops() == self.stopping.since.load(Ordering::SeqCst)).then(submit)
    }

    /// Run `f` when he says stop to the voice itself (over our own line, or
    /// going on after a command), in place of the voice stopping by itself: the
    /// session then stops everything, as for the Stop key. Without one the
    /// voice stops itself and the turn, as before. Set once.
    pub fn on_spoken_stop(&self, f: Arc<dyn Fn() + Send + Sync>) {
        let _ = self.on_spoken_stop.set(f);
    }

    /// He said stop to the voice itself ([`on_spoken_stop`](Self::on_spoken_stop)).
    pub(super) fn said_stop(&self, coordinator: &cc_core::workers::Coordinator) {
        match self.on_spoken_stop.get() {
            Some(f) => f(),
            None => {
                self.stop();
                coordinator.stop_foreground();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::config::Config;

    fn voice() -> Arc<Voice> {
        let mut cfg = Config::default();
        cfg.voice.output_device = "no such speaker (test)".into();
        let ui = async_channel::unbounded().0;
        Voice::new(&cfg, ui, Arc::new(crate::NoSecrets))
    }

    /// What was heard is submitted (and may say "Okay, I stopped that.")
    /// while the event fan-out decides on a line: it asks for the Stops with
    /// that decision held, so it must never wait for the one submitting.
    #[test]
    fn the_stops_are_known_while_something_is_submitted() {
        let v = voice();
        let (tx, rx) = std::sync::mpsc::channel();
        let known = v.unless_stopped(|| {
            let v = v.clone();
            std::thread::spawn(move || tx.send(v.stops()));
            rx.recv_timeout(std::time::Duration::from_secs(5))
        });
        assert_eq!(known, Some(Ok(0)));
    }

    /// The words were ready in the very moment of the Stop: they are sent
    /// before it (and the turn is then stopped) or never.
    #[tokio::test]
    async fn what_was_heard_is_never_submitted_after_the_stop() {
        let v = voice();
        let sent = v.until_stopped(async { v.unless_stopped(|| 1) }).await;
        assert_eq!(sent, Some(Some(1)));
        let late = v.until_stopped(async {
            v.stop();
            v.unless_stopped(|| 1)
        });
        assert_eq!(late.await, Some(None));
        // The next listening is its own.
        let next = v.until_stopped(async { v.unless_stopped(|| 1) }).await;
        assert_eq!(next, Some(Some(1)));
    }
}
