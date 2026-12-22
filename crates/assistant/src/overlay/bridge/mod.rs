//! The pure mapping from [`UiEvent`]s to overlay calls (tested here).
//!
//! Background tasks (the back desk) never drive the pill's state, pointer or
//! highlights: the user's screen is not where they work. They show up as the
//! chip count, their approval cards and their hand-off card.

mod agent;

use super::OverlayCaps;
use crate::{UiEvent, VoiceState};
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
    busy: usize,
    /// The extension has `Card` (v3).
    pub cards: bool,
    /// The extension has `Annotate` and `ShowImage` (v4).
    pub marks: bool,
    /// Pictures shown so far (their ids).
    images: u64,
    /// The extension has `SetPrivacy` (v5).
    pub privacy: bool,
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

    fn rest(&self) -> &'static str {
        if self.busy > 0 {
            "thinking"
        } else {
            self.voice.map_or("idle", voice_name)
        }
    }

    /// Overlay calls for one UI event (pure, for testing).
    pub fn map(&mut self, event: &UiEvent) -> Vec<Call> {
        match event {
            UiEvent::Voice(v) => {
                self.voice = Some(*v);
                // While an agent works, idle voice states should not hide that.
                let s = match v {
                    VoiceState::Idle | VoiceState::Armed | VoiceState::FollowUp
                        if self.busy > 0 =>
                    {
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
            UiEvent::Review {
                id,
                worker,
                action,
                reason,
                ..
            } if is_background(*worker) => {
                let title = format!("Background task wants to: {}", action.label());
                if self.cards {
                    vec![Call::Card(
                        *id,
                        title,
                        reason.clone(),
                        REVIEW_BUTTONS.iter().map(|s| s.to_string()).collect(),
                    )]
                } else {
                    // Older overlays only have countdown or Allow cards: never a countdown.
                    vec![Call::Ask(*id, title, reason.clone())]
                }
            }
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
            UiEvent::DismissCard(id) => vec![Call::Dismiss(*id)],
            UiEvent::Privacy(json) if self.privacy => vec![Call::Privacy(json.clone())],
            UiEvent::Privacy(_) => vec![],
            // The settings window is the panel's (GTK), never the overlay's.
            UiEvent::Settings => vec![],
            UiEvent::Background(n) => vec![Call::Background(*n as u32, String::new())],
            UiEvent::BackgroundWaiting(_) => vec![],
            UiEvent::Peek(_) => vec![],
            UiEvent::Confirm { id, action, .. } => vec![Call::Ask(
                *id,
                action.label(),
                action.message.clone().unwrap_or_default(),
            )],
            UiEvent::Review {
                id,
                action,
                reason,
                seconds,
                ..
            } => vec![Call::Review(*id, action.label(), reason.clone(), *seconds)],
            UiEvent::Agent(e) => self.agent(e),
            UiEvent::Toggle | UiEvent::Show => vec![],
        }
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
mod tests {
    use super::*;
    use cc_core::{Action, AgentEvent};

    /// What the extension of protocol `version` can show (cards from v3, marks
    /// from v4, the hidden-apps menu from v5).
    pub(super) fn caps(version: u32) -> OverlayCaps {
        OverlayCaps {
            cards: version >= 3,
            marks: version >= 4,
            privacy: version >= 5,
        }
    }

    fn click(message: &str) -> Action {
        serde_json::from_str(&format!(
            r#"{{"action":"click","x":0.25,"y":0.5,"message":"{message}"}}"#
        ))
        .unwrap()
    }

    #[test]
    fn agent_turn_maps_to_state_pointer_and_caption() {
        let mut b = Bridge::default();
        let started = UiEvent::Agent(AgentEvent::Started {
            worker: 0,
            prompt: "x".into(),
        });
        assert_eq!(b.map(&started), vec![Call::Clear, Call::State("thinking")]);
        let planned = UiEvent::Agent(AgentEvent::Planned {
            worker: 0,
            action: click("Click Save"),
            // On the whole desktop the click is elsewhere than in the screenshot.
            at: Some(cc_core::action::Point { x: 0.625, y: 0.5 }),
            plan: cc_core::StepPlan::Runs,
        });
        assert_eq!(
            b.map(&planned),
            vec![
                Call::State("acting"),
                Call::Pointer(0.625, 0.5),
                Call::Caption("status", "Click Save".into())
            ]
        );
        // Voice going idle mid-turn keeps showing work in progress.
        assert_eq!(
            b.map(&UiEvent::Voice(VoiceState::Armed)),
            vec![Call::State("thinking")]
        );
        let done = UiEvent::Agent(AgentEvent::Finished { worker: 0 });
        assert_eq!(b.map(&done), vec![Call::State("armed"), Call::Dismiss(0)]);
    }

    #[test]
    fn follow_up_window_has_its_own_state() {
        let mut b = Bridge::default();
        assert_eq!(
            b.map(&UiEvent::Voice(VoiceState::FollowUp)),
            vec![Call::State("followup")]
        );
        b.map(&UiEvent::Agent(AgentEvent::Started {
            worker: 0,
            prompt: "x".into(),
        }));
        assert_eq!(
            b.map(&UiEvent::Voice(VoiceState::FollowUp)),
            vec![Call::State("thinking")]
        );
    }

    #[test]
    fn partial_transcripts_accumulate() {
        let mut b = Bridge::default();
        b.map(&UiEvent::AssistantPartial("Hel".into()));
        assert_eq!(
            b.map(&UiEvent::AssistantPartial("lo".into())),
            vec![Call::Caption("assistant", "Hello".into())]
        );
        b.map(&UiEvent::UserSaid("next".into()));
        assert_eq!(
            b.map(&UiEvent::AssistantPartial("A".into())),
            vec![Call::Caption("assistant", "A".into())]
        );
    }

    #[test]
    fn reviews_go_to_the_overlay_not_the_panel() {
        let mut b = Bridge::default();
        let review = UiEvent::Review {
            id: 7,
            worker: 0,
            action: click("Send"),
            reason: "Send the email".into(),
            seconds: 3,
            about: cc_core::action::about::about(&click("Send"), None, None),
        };
        assert_eq!(
            b.map(&review),
            vec![Call::Review(
                7,
                "Click at 25%, 50%".into(),
                "Send the email".into(),
                3
            )]
        );
        assert!(!Bridge::panel_wants(&review));
        assert!(Bridge::panel_wants(&UiEvent::Notice("hi".into())));
    }

    #[test]
    fn background_work_stays_off_the_users_pill() {
        let mut b = Bridge::default();
        let w = cc_core::workers::BACKGROUND_BASE;
        for e in [
            AgentEvent::Started {
                worker: w,
                prompt: "x".into(),
            },
            AgentEvent::Planned {
                worker: w,
                action: click("Click Search"),
                at: None,
                plan: cc_core::StepPlan::Runs,
            },
            AgentEvent::Status {
                worker: w,
                text: "Thinking…".into(),
            },
            AgentEvent::Reply {
                worker: w,
                text: "done".into(),
            },
            AgentEvent::Finished { worker: w },
        ] {
            assert_eq!(
                b.map(&UiEvent::Agent(e)),
                vec![],
                "background events are silent"
            );
        }
        assert_eq!(
            b.map(&UiEvent::Agent(AgentEvent::Error {
                worker: w,
                message: "no network".into()
            })),
            vec![Call::Caption(
                "notice",
                "Background task: no network".into()
            )]
        );
        assert!(matches!(
            b.map(&UiEvent::Background(2)).as_slice(),
            [Call::Background(2, _)]
        ));
    }

    #[test]
    fn background_reviews_wait_for_an_answer() {
        let review = UiEvent::Review {
            id: 9,
            worker: cc_core::workers::BACKGROUND_BASE,
            action: click("Submit"),
            reason: "Submits the form".into(),
            seconds: 0,
            about: cc_core::action::about::about(&click("Submit"), None, None),
        };
        let mut v3 = Bridge::new(caps(3));
        match v3.map(&review).as_slice() {
            [Call::Card(9, title, detail, buttons)] => {
                assert!(title.starts_with("Background task wants to"));
                assert_eq!(detail, "Submits the form");
                assert!(buttons.iter().any(|b| b.starts_with("approve=")));
                assert!(buttons.iter().any(|b| b.starts_with("peek=")));
            }
            other => panic!("{other:?}"),
        }
        let mut v2 = Bridge::default();
        assert!(matches!(v2.map(&review).as_slice(), [Call::Ask(9, _, _)]));
    }

    #[test]
    fn the_hidden_apps_list_goes_to_overlays_that_know_it() {
        let e = UiEvent::Privacy("[]".into());
        assert_eq!(
            Bridge::new(caps(5)).map(&e),
            vec![Call::Privacy("[]".into())]
        );
        assert!(Bridge::new(caps(4)).map(&e).is_empty());
        assert!(!Bridge::panel_wants(&e));
    }

    #[test]
    fn hand_offs_become_cards() {
        let h = UiEvent::HandOff {
            id: 1 << 40,
            title: "Done: Flights".into(),
            summary: "Cheapest is $212.".into(),
            buttons: vec!["show=Show me".into(), "dismiss=Dismiss".into()],
        };
        let mut v3 = Bridge::new(caps(3));
        assert!(matches!(v3.map(&h).as_slice(), [Call::Card(_, _, _, b)] if b.len() == 2));
        let mut v2 = Bridge::default();
        assert_eq!(
            v2.map(&h),
            vec![Call::Caption(
                "assistant",
                "Done: Flights: Cheapest is $212.".into()
            )]
        );
    }
}
