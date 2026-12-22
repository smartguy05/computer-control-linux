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

use cc_core::{ActionKind, AgentEvent};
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
        Self { window, open: None }
    }

    /// `words` were sent at `at` and started a foreground turn: open the
    /// window for them (a new command replaces an older one's).
    pub fn sent(&mut self, words: &str, at: Instant) {
        if self.window.is_zero() {
            self.open = None;
            return;
        }
        self.open = Some(Open {
            words: words.trim().to_string(),
            sent: at,
            until: at + self.window,
            deaf_until: None,
            begun: false,
        });
    }

    /// A cue (the heard or working tone) plays until `until`: speech starting
    /// before then is the cue, not him.
    pub fn cue_until(&mut self, until: Instant) {
        if let Some(o) = &mut self.open {
            o.deaf_until = Some(o.deaf_until.map_or(until, |d| d.max(until)));
        }
    }

    /// The turn did something he cannot take back or began answering, a
    /// spoken approval asked, or the turn ended: closed, also during a
    /// recording [`begun`](Self::begin).
    pub fn close(&mut self) {
        self.open = None;
    }

    /// Whether speech starting at `at` would carry on.
    pub fn is_open(&self, at: Instant) -> bool {
        self.open.as_ref().is_some_and(|o| o.takes(at))
    }

    /// Speech started at `at`: true when it carries on. The window is then
    /// held, past its end, until [`end`](Self::end), unless it is closed.
    pub fn begin(&mut self, at: Instant) -> bool {
        match &mut self.open {
            Some(o) if o.begun || o.takes(at) => {
                o.begun = true;
                true
            }
            _ => false,
        }
    }

    /// What [`began`](Self::begin) was only noise (a cough, a chair): the
    /// window goes on as before, to its own end.
    pub fn release(&mut self) {
        if let Some(o) = &mut self.open {
            o.begun = false;
        }
    }

    /// What he said was heard: the earlier words and how long ago they were
    /// sent, when the window was still open (then join and send again), else
    /// `None` (the new words go the usual way). The window closes either way.
    pub fn end(&mut self, at: Instant) -> Option<(String, Duration)> {
        let o = self.open.take()?;
        o.begun
            .then(|| (o.words, at.saturating_duration_since(o.sent)))
    }
}

/// Whether `event` ends the carry-on: the foreground turn planned or ran a
/// step (anything but choosing a monitor to look at), showed or wrote
/// something, began or gave its reply, failed or finished. Screenshots and
/// status lines do not; nor does anything of a background or extra assistant.
pub fn closes(event: &AgentEvent) -> bool {
    if event.worker() != 0 {
        return false;
    }
    match event {
        AgentEvent::Planned { action, .. } => action.action != ActionKind::Look,
        AgentEvent::Executed { .. }
        | AgentEvent::Skipped { .. }
        | AgentEvent::Highlight { .. }
        | AgentEvent::Annotate { .. }
        | AgentEvent::ToolOutput { .. }
        | AgentEvent::ReplyDelta { .. }
        | AgentEvent::Reply { .. }
        | AgentEvent::Error { .. }
        | AgentEvent::Finished { .. } => true,
        AgentEvent::Started { .. }
        | AgentEvent::Screen { .. }
        | AgentEvent::Status { .. }
        | AgentEvent::ReplyAbandoned { .. } => false,
    }
}

/// The earlier words and the new ones as one request ("open my email" +
/// "from Bob" = "open my email from Bob"): a trailing full stop of the earlier
/// part is dropped, since he had not finished.
pub fn join(earlier: &str, more: &str) -> String {
    let earlier = earlier.trim();
    let more = more.trim();
    if more.is_empty() {
        return earlier.to_string();
    }
    // "…email." + "from Bob": he had not finished, so the stop goes (an
    // ellipsis or a question mark stays).
    let earlier = match earlier.strip_suffix('.') {
        Some(rest) if !rest.ends_with('.') => rest,
        _ => earlier,
    };
    if earlier.is_empty() {
        return more.to_string();
    }
    format!("{earlier} {more}")
}

impl Open {
    /// Whether speech starting at `at` is him going on: in time, and not a
    /// cue's echo.
    fn takes(&self, at: Instant) -> bool {
        at <= self.until && self.deaf_until.is_none_or(|d| at >= d)
    }
}

#[cfg(test)]
#[path = "carry_on_tests.rs"]
mod tests;
