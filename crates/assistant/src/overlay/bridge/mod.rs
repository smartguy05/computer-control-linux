//! The pure mapping from [`UiEvent`]s to overlay calls (tested here).
//!
//! Background tasks (the back desk) never drive the pill's state, pointer or
//! highlights: the user's screen is not where they work. They show up as the
//! chip count, their approval cards and their hand-off card.

mod agent;
mod showing;

use super::{OverlayCaps, background_words};
use crate::confirm::{Peek, review_text};
use crate::{UiEvent, VoiceState};
use cc_core::AgentEvent;
use cc_core::action::about::About;
use cc_core::workers::is_background;

/// One overlay method call.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    State(&'static str),
    Caption(&'static str, String),
    Highlight(f64, f64, f64, f64, String),
    Pointer(f64, f64),
    Clear,
    Review(u64, String, String, u32),
    Ask(u64, String, String),
    /// Remove review cards; 0 = all.
    Dismiss(u64),
    ShowEntry,
    /// v3: a card with the app's own buttons.
    Card(u64, String, String, Vec<String>),
    /// v3: background tasks running or queued, and the chip's words
    /// (`overlay::background_words`: "1 background task needs you").
    Background(u32, String),
    /// v4: several marks at once, as the JSON list of shapes.
    Annotate(String),
    /// v4: a floating picture (id, file path, title), kept until the user closes it.
    Image(u64, String, String),
    /// v5: the sensitive apps (JSON) for the pill's menu.
    Privacy(String),
}

/// Buttons on a background task's approval card.
pub const REVIEW_BUTTONS: [&str; 4] = [
    "approve=Approve",
    "skip=Skip",
    "peek=Peek",
    "stop=Stop task",
];

/// What the bridge remembers between events.
#[derive(Debug, Default)]
pub struct Bridge {
    voice: Option<VoiceState>,
    partial: String,
    /// The turns running and stopped, and the cards that wait.
    showing: showing::Showing,
    /// The extension has `Card` (v3).
    pub cards: bool,
    /// The extension has `Annotate` and `ShowImage` (v4).
    pub marks: bool,
    /// Pictures shown so far (their ids).
    images: u64,
    /// The extension has `SetPrivacy` (v5).
    pub privacy: bool,
    /// Background tasks running or queued (the chip's count).
    background: usize,
    /// A background task's step waits for the user's answer.
    background_waiting: bool,
}

fn voice_name(v: VoiceState) -> &'static str {
    match v {
        VoiceState::Idle => "idle",
        VoiceState::Armed => "armed",
        VoiceState::FollowUp => "followup",
        VoiceState::Listening => "listening",
        VoiceState::Thinking => "thinking",
        VoiceState::Speaking => "speaking",
        VoiceState::Live => "live",
    }
}

impl Bridge {
    /// A bridge for an overlay that can show `caps`.
    pub fn new(caps: OverlayCaps) -> Self {
        Self {
            cards: caps.cards,
            privacy: caps.privacy,
            marks: caps.marks,
            ..Self::default()
        }
    }

    /// The overlay is another one, which can show `caps` (what it should show
    /// is kept: [`snapshot`](Self::snapshot)).
    pub fn set_caps(&mut self, caps: OverlayCaps) {
        self.cards = caps.cards;
        self.privacy = caps.privacy;
        self.marks = caps.marks;
    }

    /// Whether a foreground turn runs.
    fn busy(&self) -> bool {
        !self.showing.running.is_empty()
    }

    fn rest(&self) -> &'static str {
        if self.busy() {
            "thinking"
        } else {
            self.voice.map_or("idle", voice_name)
        }
    }

    /// Overlay calls for one UI event (pure, for testing).
    pub fn map(&mut self, event: &UiEvent) -> Vec<Call> {
        // A turn's end is always followed: another may begin after it.
        if !matches!(
            event,
            UiEvent::Agent(AgentEvent::Started { .. } | AgentEvent::Finished { .. })
        ) && self.showing.is_stopped(event)
        {
            return vec![];
        }
        self.showing.follow(event);
        match event {
            UiEvent::Voice(v) => {
                self.voice = Some(*v);
                // While an agent works, idle voice states should not hide that.
                let s = match v {
                    VoiceState::Idle | VoiceState::Armed | VoiceState::FollowUp if self.busy() => {
                        "thinking"
                    }
                    _ => voice_name(*v),
                };
                vec![Call::State(s)]
            }
            UiEvent::UserSaid(t) => {
                self.partial.clear();
                vec![Call::Caption("user", t.clone())]
            }
            UiEvent::AssistantPartial(t) => {
                self.partial.push_str(t);
                vec![Call::Caption("assistant", self.partial.clone())]
            }
            UiEvent::Notice(t) => vec![Call::Caption("notice", t.clone())],
            UiEvent::Confirm { .. } | UiEvent::Review { .. } | UiEvent::HandOff { .. } => {
                self.card(event)
            }
            UiEvent::DismissCard(id) => vec![Call::Dismiss(*id)],
            UiEvent::Privacy(json) if self.privacy => vec![Call::Privacy(json.clone())],
            UiEvent::Privacy(_) => vec![],
            // The settings window is the panel's (GTK), never the overlay's.
            UiEvent::Settings => vec![],
            UiEvent::Stopped(v) => {
                self.voice = Some(*v);
                self.stop()
            }
            UiEvent::Background(n) => {
                self.background = *n;
                vec![self.chip()]
            }
            // With no task counted there is no chip to change.
            UiEvent::BackgroundWaiting(w) => {
                self.background_waiting = *w;
                if self.background == 0 {
                    vec![]
                } else {
                    vec![self.chip()]
                }
            }
            UiEvent::Peek(_) => vec![],
            UiEvent::Agent(e) => self.agent(e),
            UiEvent::Toggle | UiEvent::Show => vec![],
        }
    }

    /// The call for a card's event ([`UiEvent::Confirm`], [`UiEvent::Review`]
    /// or [`UiEvent::HandOff`]).
    fn card(&self, event: &UiEvent) -> Vec<Call> {
        match event {
            UiEvent::Review {
                id,
                worker,
                reason,
                about,
                ..
            } if is_background(*worker) => self.background_card(*id, *worker, about, reason),
            UiEvent::Confirm {
                id, worker, about, ..
            } if is_background(*worker) => self.background_card(*id, *worker, about, ""),
            UiEvent::HandOff {
                id,
                title,
                summary,
                buttons,
            } => {
                if self.cards {
                    vec![Call::Card(
                        *id,
                        title.clone(),
                        summary.clone(),
                        buttons.clone(),
                    )]
                } else {
                    vec![Call::Caption("assistant", format!("{title}: {summary}"))]
                }
            }
            UiEvent::Confirm {
                id, worker, about, ..
            } => {
                let card = review_text(*worker, about, "", Peek::NotOffered);
                vec![Call::Ask(*id, card.title, card.detail)]
            }
            UiEvent::Review {
                id,
                worker,
                reason,
                seconds,
                about,
                ..
            } => {
                let card = review_text(*worker, about, reason, Peek::NotOffered);
                // It waits. The extension would count a review of 0 seconds
                // down from 1, and run the step.
                if *seconds == 0 {
                    return vec![Call::Ask(*id, card.title, card.detail)];
                }
                vec![Call::Review(*id, card.title, card.detail, *seconds)]
            }
            _ => vec![],
        }
    }

    /// A background step's card (review or confirm): v3's card with Approve,
    /// Skip, Peek and Stop task, else an older overlay's Allow card (never a
    /// countdown), which has no Peek and so never mentions it.
    fn background_card(&self, id: u64, worker: usize, about: &About, reason: &str) -> Vec<Call> {
        if self.cards {
            let card = review_text(worker, about, reason, Peek::Offered);
            vec![Call::Card(
                id,
                card.title,
                card.detail,
                REVIEW_BUTTONS.iter().map(|s| s.to_string()).collect(),
            )]
        } else {
            let card = review_text(worker, about, reason, Peek::NotOffered);
            vec![Call::Ask(id, card.title, card.detail)]
        }
    }

    /// The chip: its count and words (`overlay::background_words`).
    fn chip(&self) -> Call {
        Call::Background(
            self.background as u32,
            background_words(self.background, self.background_waiting),
        )
    }

    /// The steps that wait for an answer now, for the panel when the overlay
    /// that asked went away (no review among them counts down).
    pub fn questions(&self) -> impl Iterator<Item = (u64, &UiEvent)> {
        self.showing.questions()
    }

    /// Whether the GTK panel should also get this event when the overlay is up.
    pub fn panel_wants(event: &UiEvent) -> bool {
        !matches!(
            event,
            UiEvent::Confirm { .. } | UiEvent::Review { .. } | UiEvent::Privacy(_)
        )
    }
}

#[cfg(test)]
mod about_tests;
#[cfg(test)]
mod tests;
