//! The turn clock: joins the voice's stamps (wake word, listening, end of
//! speech, transcript, first audio) and the agent's (start, first token, each
//! step, finish) into one [`TurnTiming`] per foreground turn, which the session
//! logs as its `turn timing:` line. Instants are passed in, so it is pure.
//!
//! The voice stamps a command before it is submitted; they belong to the next
//! foreground turn that starts. A command never submitted (noise, a rejected
//! wake word) or submitted without starting a foreground turn (a background
//! request, a steering note, one the interceptor handled) is
//! [`dropped`](TurnClock::dropped), and stamps no turn picked up within
//! [`PENDING_TTL`] are ignored, so they never reach a later typed request.
//! Background and extra assistants are never timed here.
//!
//! The end of speech is the end of the last recording (a command said after
//! the wake word and a pause, or more said after a pause), and `stt` is that
//! recording's first transcription; the listening between is `more listening`.

use cc_core::timing::{StepTimes, TurnTiming};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Longest a submitted command's stamps wait for its turn to start: a turn
/// the voice queued starts at once (its `Started` event comes through a
/// channel), so older stamps belong to no turn.
pub const PENDING_TTL: Duration = Duration::from_secs(30);

/// Shared by the voice and the session's event fan-out. Cheap to clone.
#[derive(Clone, Default)]
pub struct TurnClock {
    inner: Arc<Mutex<Inner>>,
}

#[derive(Default)]
struct Inner {
    /// Turns finished so far.
    count: u64,
    /// The voice's stamps for the command not yet started.
    pending: Spoken,
    /// The turn running now.
    current: Option<Running>,
    /// A turn that ended, waiting for its reply's first audio ([`TurnClock::ended`]).
    closing: Option<Running>,
    /// Turns closed by the next one starting, not logged yet.
    ready: Vec<TurnTiming>,
    /// Steps told before their turn's start reached the clock (the agent
    /// tells its steps at once; its events come through a channel).
    early: (usize, StepTimes),
}

fn sum(into: &mut StepTimes, times: &StepTimes) {
    into.model += times.model;
    into.act += times.act;
    into.paced += times.paced;
    into.review += times.review;
}

/// What the voice measured before a command was submitted.
#[derive(Default, Clone)]
struct Spoken {
    wake_heard: Option<Instant>,
    wake_check: Option<Duration>,
    listening: Option<Instant>,
    speech_ended: Option<Instant>,
    stt: Option<(&'static str, Duration)>,
    more_listening: Option<Duration>,
    turn_check: Option<Duration>,
    extra_wait: Option<Duration>,
    follow_up_check: Option<Duration>,
    carried_on: Option<Duration>,
    submitted: Option<Instant>,
}

struct Running {
    spoken: Spoken,
    started: Instant,
    first_token: Option<Instant>,
    first_audio: Option<Instant>,
    steps: usize,
    parts: StepTimes,
    ended: Option<Instant>,
    /// Our lines waited for him (`held`).
    held: Option<Duration>,
}

fn add(to: &mut Option<Duration>, took: Duration) {
    *to = Some(to.unwrap_or_default() + took);
}

impl TurnClock {
    pub fn new() -> Self {
        Self::default()
    }

    fn with<T>(&self, f: impl FnOnce(&mut Inner) -> T) -> T {
        f(&mut self.inner.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn running(&self, f: impl FnOnce(&mut Running)) {
        self.with(|i| {
            if let Some(r) = &mut i.current {
                f(r);
            }
        });
    }

    /// The turn that first audio belongs to: one that ended and still waits
    /// for its reply, else the one running.
    fn heard(&self, f: impl FnOnce(&mut Running)) {
        self.with(|i| {
            if let Some(r) = i.closing.as_mut().or(i.current.as_mut()) {
                f(r);
            }
        });
    }

    /// The wake word was detected: a new command begins.
    pub fn wake_heard(&self, at: Instant) {
        self.with(|i| {
            i.pending = Spoken {
                wake_heard: Some(at),
                ..Spoken::default()
            }
        });
    }

    /// The local wake word double check took `took`.
    pub fn wake_checked(&self, took: Duration) {
        self.with(|i| i.pending.wake_check = Some(took));
    }

    /// Listening began (the pill shows Listening; the listening cue).
    pub fn listening(&self, at: Instant) {
        self.with(|i| {
            i.pending.listening.get_or_insert(at);
        });
    }

    /// He stopped talking: a recording ended. A later recording of the same
    /// command (said after a pause, or more said after one) moves it, and the
    /// next transcription is that recording's.
    pub fn speech_ended(&self, at: Instant) {
        self.with(|i| {
            i.pending.speech_ended = Some(at);
            i.pending.stt = None;
        });
    }

    /// One round of speech to text by `engine` took `took`. Only the first
    /// round after the last end of speech counts as `stt`.
    pub fn transcribed(&self, engine: &'static str, took: Duration) {
        self.with(|i| {
            i.pending.stt.get_or_insert((engine, took));
        });
    }

    /// Listening on after the first round (he went on talking, a thinking pause).
    pub fn listened_more(&self, took: Duration) {
        self.with(|i| add(&mut i.pending.more_listening, took));
    }

    /// One turn check took `took` (summed over a command).
    pub fn turn_checked(&self, took: Duration) {
        self.with(|i| add(&mut i.pending.turn_check, took));
    }

    /// The turn check's graded wait listened `took` (summed over a command),
    /// whether or not he went on.
    pub fn waited(&self, took: Duration) {
        self.with(|i| add(&mut i.pending.extra_wait, took));
    }

    /// He went on talking after his command was sent: the turn started for it
    /// ran `took` before it was stopped, and the joined words are this
    /// command. Kept with the pending stamps (a later `wake_heard` or
    /// `dropped` clears it, as the others).
    pub fn carried_on(&self, took: Duration) {
        self.with(|i| i.pending.carried_on = Some(took));
    }

    /// The follow-up's "meant for me?" check took `took`.
    pub fn follow_up_checked(&self, took: Duration) {
        self.with(|i| add(&mut i.pending.follow_up_check, took));
    }

    /// The transcript was submitted.
    pub fn submitted(&self, at: Instant) {
        self.with(|i| i.pending.submitted = Some(at));
    }

    /// The command was not submitted: forget its stamps.
    pub fn dropped(&self) {
        self.with(|i| i.pending = Spoken::default());
    }

    /// The foreground turn started (`AgentEvent::Started` of worker 0). The
    /// voice's stamps belong to it only when its command was submitted.
    pub fn started(&self, at: Instant) {
        self.with(|i| {
            // A turn still waiting for its first audio is over now.
            if let Some(r) = i.closing.take() {
                let timing = i.build(r);
                i.ready.push(timing);
            }
            // A command still being spoken stays pending for its own turn;
            // stamps nobody picked up in time belong to no turn.
            let fresh = |t: Instant| at.saturating_duration_since(t) <= PENDING_TTL;
            let spoken = if i.pending.submitted.is_some_and(fresh) {
                std::mem::take(&mut i.pending)
            } else {
                if i.pending.submitted.is_some() {
                    i.pending = Spoken::default();
                }
                Spoken::default()
            };
            let (steps, parts) = std::mem::take(&mut i.early);
            i.current = Some(Running {
                spoken,
                started: at,
                first_token: None,
                first_audio: None,
                steps,
                parts,
                ended: None,
                held: None,
            });
        });
    }

    /// A token of the answer arrived (only the first counts).
    pub fn first_token(&self, at: Instant) {
        self.running(|r| {
            r.first_token.get_or_insert(at);
        });
    }

    /// Audio for this turn started playing (only the first counts; not
    /// "Still working on it.").
    pub fn first_audio(&self, at: Instant) {
        self.heard(|r| {
            r.first_audio.get_or_insert(at);
        });
    }

    /// One of this turn's lines waited `took` to start while he carried on
    /// (summed).
    pub fn held(&self, took: Duration) {
        self.heard(|r| add(&mut r.held, took));
    }

    /// One step of the turn is over.
    pub fn step(&self, times: &StepTimes) {
        self.with(|i| match &mut i.current {
            Some(r) => {
                r.steps += 1;
                sum(&mut r.parts, times);
            }
            None => {
                i.early.0 += 1;
                sum(&mut i.early.1, times);
            }
        });
    }

    /// The turn ended at `at`; its reply may still be about to play, so its
    /// record waits for [`close`](Self::close) (first audio still counts).
    pub fn ended(&self, at: Instant) {
        self.with(|i| {
            if let Some(mut r) = i.current.take() {
                r.ended = Some(at);
                if let Some(old) = i.closing.replace(r) {
                    let timing = i.build(old);
                    i.ready.push(timing);
                }
            }
        });
    }

    /// Whether an ended turn still waits for its first audio.
    pub fn awaiting_audio(&self) -> bool {
        self.with(|i| i.closing.as_ref().is_some_and(|r| r.first_audio.is_none()))
    }

    /// The records of the turns that ended, oldest first.
    pub fn close(&self) -> Vec<TurnTiming> {
        self.with(|i| {
            let mut out = std::mem::take(&mut i.ready);
            if let Some(r) = i.closing.take() {
                let timing = i.build(r);
                out.push(timing);
            }
            out
        })
    }

    /// The turn ended: its record, and a fresh start for the next one. `None`
    /// when no turn was started.
    pub fn finished(&self, at: Instant) -> Option<TurnTiming> {
        self.with(|i| {
            let mut r = i.current.take()?;
            r.ended = Some(at);
            Some(i.build(r))
        })
    }
}

impl Inner {
    fn build(&mut self, r: Running) -> TurnTiming {
        self.count += 1;
        let s = &r.spoken;
        let between = |a: Option<Instant>, b: Option<Instant>| match (a, b) {
            (Some(a), Some(b)) => Some(b.saturating_duration_since(a)),
            _ => None,
        };
        let from = s.submitted.unwrap_or(r.started);
        let at = r.ended.unwrap_or(r.started);
        TurnTiming {
            id: self.count,
            wake_check: s.wake_check,
            wake_to_listening: between(s.wake_heard, s.listening),
            stt: s.stt,
            more_listening: s.more_listening,
            turn_check: s.turn_check,
            extra_wait: s.extra_wait,
            follow_up_check: s.follow_up_check,
            carried_on: s.carried_on,
            speech_end_to_transcript: between(s.speech_ended, s.submitted),
            queued: between(s.submitted, Some(r.started)),
            first_token: between(Some(from), r.first_token),
            first_audio: between(Some(from), r.first_audio),
            held: r.held,
            speech_end_to_first_audio: between(s.speech_ended, r.first_audio),
            steps: r.steps,
            parts: r.parts,
            total: at.saturating_duration_since(r.started),
        }
    }
}
