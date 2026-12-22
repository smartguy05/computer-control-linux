//! Carrying on after a cut-off (`voice.carry_on_ms`): he paused, his command
//! was sent, and he started talking again. If that is soon enough and the
//! turn has done nothing yet (no step planned that acts, no reply begun, no
//! approval asked), the turn is stopped and the new words are joined to the
//! earlier ones and sent again, with no wake word and no "was that said to
//! me?" check: he was mid-sentence. Otherwise what he says takes the usual
//! path (a steering note to the running turn, or a follow-up after it).
//!
//! Pure: the clock is passed in. The voice opens the window when a command
//! starts a foreground turn ([`CarryOn::sent`]), the session's event fan-out
//! closes it ([`closes`]), the hands-free gate asks [`CarryOn::is_open`] and
//! the recording pins it ([`CarryOn::begin`]) until it is heard
//! ([`CarryOn::end`]).

use cc_core::AgentEvent;
use std::time::{Duration, Instant};

/// The carry-on window of one sent command.
#[derive(Debug, Clone, Default)]
pub struct CarryOn {
    window: Duration,
    open: Option<Open>,
}

#[derive(Debug, Clone)]
struct Open {
    words: String,
    sent: Instant,
    until: Instant,
    /// Speech starting before this is a cue's echo, not him.
    deaf_until: Option<Instant>,
    /// Speech started in time and is being recorded.
    begun: bool,
}

impl CarryOn {
    /// `window` long after each command; zero: never open.
    pub fn new(window: Duration) -> Self {
        let _ = window;
        todo!("P2: the carry-on window")
    }

    /// `words` were sent at `at` and started a foreground turn: open the
    /// window for them (a new command replaces an older one's).
    pub fn sent(&mut self, words: &str, at: Instant) {
        let _ = (words, at);
        todo!("P2: open the window")
    }

    /// A cue (the heard or working tone) plays until `until`: speech starting
    /// before then is the cue, not him.
    pub fn cue_until(&mut self, until: Instant) {
        let _ = until;
        todo!("P2: deaf while a cue plays")
    }

    /// The turn did something he cannot take back or began answering, a
    /// spoken approval asked, or the turn ended: closed, also during a
    /// recording [`begun`](Self::begin).
    pub fn close(&mut self) {
        todo!("P2: close the window")
    }

    /// Whether speech starting at `at` would carry on.
    pub fn is_open(&self, at: Instant) -> bool {
        let _ = at;
        todo!("P2: whether the window is open")
    }

    /// Speech started at `at`: true when it carries on. The window is then
    /// held, past its end, until [`end`](Self::end), unless it is closed.
    pub fn begin(&mut self, at: Instant) -> bool {
        let _ = at;
        todo!("P2: hold the window while he talks")
    }

    /// What [`began`](Self::begin) was only noise (a cough, a chair): the
    /// window goes on as before, to its own end.
    pub fn release(&mut self) {
        todo!("P2: noise leaves the window open")
    }

    /// What he said was heard: the earlier words and how long ago they were
    /// sent, when the window was still open (then join and send again), else
    /// `None` (the new words go the usual way). The window closes either way.
    pub fn end(&mut self, at: Instant) -> Option<(String, Duration)> {
        let _ = at;
        todo!("P2: the earlier words to join")
    }
}

/// Whether `event` ends the carry-on: the foreground turn planned or ran a
/// step (anything but choosing a monitor to look at), showed or wrote
/// something, began or gave its reply, failed or finished. Screenshots and
/// status lines do not; nor does anything of a background or extra assistant.
pub fn closes(event: &AgentEvent) -> bool {
    let _ = event;
    todo!("P2: which events end the carry-on")
}

/// The earlier words and the new ones as one request ("open my email" +
/// "from Bob" = "open my email from Bob"): a trailing full stop of the earlier
/// part is dropped, since he had not finished.
pub fn join(earlier: &str, more: &str) -> String {
    let _ = (earlier, more);
    todo!("P2: join the words")
}

#[cfg(test)]
#[path = "carry_on_tests.rs"]
mod tests;
