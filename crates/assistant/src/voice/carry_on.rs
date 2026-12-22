//! Carrying on after a cut-off (`voice.carry_on_ms`): he paused, his command
//! was sent, and he started talking again. If that is soon enough and the
//! turn has done nothing yet (no step planned that acts, no reply begun, no
//! approval asked), the turn is stopped and the new words are joined to the
//! earlier ones and sent again, with no wake word and no "was that said to
//! me?" check: he was mid-sentence. If the turn acted first, what he says
//! is a steering note for it (the usual mid-task path); once it answered,
//! it is dropped (never a new command without the wake word).
//!
//! Pure: the clock is passed in. The voice opens the window when a command
//! starts a foreground turn ([`CarryOn::sent`]), the session's event fan-out
//! closes it ([`closes`]), the hands-free gate asks [`CarryOn::is_open`] and
//! the recording pins it ([`CarryOn::begin`]) until it is heard
//! ([`CarryOn::end`]). A joined request opens a window of its own
//! ([`CarryOn::carried`], up to [`MAX_CARRIES`] times).

use cc_core::{ActionKind, AgentEvent};
use std::time::{Duration, Instant};

/// Most times one command is carried on (he paused three times mid-request).
pub const MAX_CARRIES: u8 = 3;

/// Longest one of our lines waits to start while his carry-on is heard
/// (`hold.rs`): what he adds is a few words ("from Bob", "and in April"),
/// ended by the short silence; past this he is saying more than a
/// continuation, and the line plays as before (which drops his recording).
pub const HOLD: Duration = Duration::from_secs(3);

/// Whether a line about to start still waits: his carry-on is being heard
/// (`hearing`) and it has waited less than [`HOLD`].
pub fn holds(hearing: bool, waited: Duration) -> bool {
    hearing && waited < HOLD
}

/// Why the window closed before he went on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Closed {
    /// The turn planned or ran a step that acts: what he says is a steering
    /// note for it (the usual mid-task path).
    Acted,
    /// The turn began or gave its answer, ended, or was stopped: what he says
    /// without the wake word is dropped, never a new command.
    Over,
}

/// What became of speech that [`began`](CarryOn::begin) in the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    /// Join it to `earlier`, sent `ago`, in place of the turn.
    Join { earlier: String, ago: Duration },
    /// A steering note for the running turn ([`Closed::Acted`]).
    Steer,
    /// Nothing ([`Closed::Over`]).
    Drop,
}

/// The carry-on window of one sent command.
#[derive(Debug, Clone, Default)]
pub struct CarryOn {
    window: Duration,
    open: Option<Open>,
    /// Why the last window closed early (the worst reason wins).
    closed: Option<Closed>,
    /// Times the current command was carried on.
    carries: u8,
    /// After a carry-on, the joined request's turn has not started yet: the
    /// replaced turn's last events must not close the new window.
    awaiting: Option<String>,
    /// His carry-on is being recorded and heard, whatever became of the
    /// window meanwhile: our lines wait ([`holds`]).
    hearing: bool,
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
        Self {
            window,
            ..Self::default()
        }
    }

    /// `words` were sent at `at` and started a foreground turn: open the
    /// window for them (a new command replaces an older one's).
    pub fn sent(&mut self, words: &str, at: Instant) {
        self.carries = 0;
        self.awaiting = None;
        self.open_for(words, at);
    }

    /// `joined` was sent at `at` in place of the turn he went on after: a
    /// window for it too (he may pause again), up to [`MAX_CARRIES`] times.
    pub fn carried(&mut self, joined: &str, at: Instant) {
        self.carries = self.carries.saturating_add(1);
        self.awaiting = Some(joined.trim().to_string());
        if self.carries >= MAX_CARRIES {
            self.open = None;
            self.closed = None;
            return;
        }
        self.open_for(joined, at);
    }

    fn open_for(&mut self, words: &str, at: Instant) {
        self.closed = None;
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

    /// One of the agents' events: the foreground turn acting or answering
    /// closes the window ([`closes`]); the replaced turn's last ones do not.
    pub fn saw(&mut self, event: &AgentEvent) {
        if let AgentEvent::Started { worker: 0, prompt } = event
            && self.awaiting.as_deref() == Some(prompt.trim())
        {
            self.awaiting = None;
            return;
        }
        if self.awaiting.is_some() {
            return;
        }
        if let Some(why) = closes(event) {
            self.close(why);
        }
    }

    /// A cue (the heard or working tone) plays until `until`: speech starting
    /// before then is the cue, not him.
    pub fn cue_until(&mut self, until: Instant) {
        if let Some(o) = &mut self.open {
            o.deaf_until = Some(o.deaf_until.map_or(until, |d| d.max(until)));
        }
    }

    /// Closed for `why`, also during a recording [`begun`](Self::begin).
    pub fn close(&mut self, why: Closed) {
        self.open = None;
        self.closed = Some(self.closed.map_or(why, |c| c.max(why)));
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

    /// His carry-on is (or is no longer) being recorded and heard.
    pub fn hearing(&mut self, on: bool) {
        self.hearing = on;
    }

    /// Whether his carry-on is being recorded and heard now.
    pub fn is_hearing(&self) -> bool {
        self.hearing
    }

    /// What [`began`](Self::begin) was only noise (a cough, a chair): the
    /// window goes on as before, to its own end.
    pub fn release(&mut self) {
        if let Some(o) = &mut self.open {
            o.begun = false;
        }
    }

    /// What he said was heard at `at`: join it while the window held, else
    /// as the window closed ([`Closed`]). The window closes either way.
    pub fn end(&mut self, at: Instant) -> Ending {
        match self.open.take() {
            Some(o) if o.begun => Ending::Join {
                ago: at.saturating_duration_since(o.sent),
                earlier: o.words,
            },
            _ => match self.closed {
                Some(Closed::Acted) => Ending::Steer,
                _ => Ending::Drop,
            },
        }
    }
}

/// Whether `event` ends the carry-on, and why: the foreground turn planned
/// or ran a step that acts (anything but choosing a monitor to look at or
/// answering: [`Closed::Acted`]); planned its answer, showed something, began
/// or gave its reply, failed or finished ([`Closed::Over`]). Screenshots and status lines do not; nor does anything
/// of a background or extra assistant.
pub fn closes(event: &AgentEvent) -> Option<Closed> {
    if event.worker() != 0 {
        return None;
    }
    match event {
        AgentEvent::Planned { action, .. } if action.action == ActionKind::Look => None,
        // Its answer: a reply, or pointing at or marking the screen.
        AgentEvent::Planned { action, .. } if action.action.is_terminal() => Some(Closed::Over),
        AgentEvent::Planned { .. }
        | AgentEvent::Executed { .. }
        | AgentEvent::Skipped { .. }
        | AgentEvent::ToolOutput { .. } => Some(Closed::Acted),
        AgentEvent::Highlight { .. }
        | AgentEvent::Annotate { .. }
        | AgentEvent::ReplyDelta { .. }
        | AgentEvent::Reply { .. }
        | AgentEvent::Error { .. }
        | AgentEvent::Finished { .. } => Some(Closed::Over),
        AgentEvent::Started { .. }
        | AgentEvent::Screen { .. }
        | AgentEvent::Status { .. }
        | AgentEvent::ReplyAbandoned { .. } => None,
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
