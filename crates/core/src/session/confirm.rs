//! Asking the user before an input action runs.

use crate::action::Action;
use crate::action::risk::Risk;
use crate::event::WorkerId;
use async_trait::async_trait;

/// The user's answer to a proposed input action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Run,
    Skip,
    Stop,
}

/// What the agent loop knows about a step it asks about: the step, the one
/// before it (a submit after typing reads the typed text back), why it was held
/// and how risky it is. A spoken question needs all of it; a card needs only the
/// step.
#[derive(Debug, Clone, Copy)]
pub struct Ask<'a> {
    pub worker: WorkerId,
    pub action: &'a Action,
    /// The step just before this one in the turn, if any.
    pub previous: Option<&'a Action>,
    /// Why the step is held for review (`confirm = "risky"`); `None` under
    /// `confirm = "every"`.
    pub reason: Option<&'a str>,
    /// `risk::risk_level(action, previous)`.
    pub risk: Risk,
}

impl<'a> Ask<'a> {
    /// The context for `action`, with its risk worked out from it and `previous`.
    pub fn new(
        worker: WorkerId,
        action: &'a Action,
        previous: Option<&'a Action>,
        reason: Option<&'a str>,
    ) -> Self {
        Self {
            worker,
            action,
            previous,
            reason,
            risk: crate::action::risk::risk_level(action, previous),
        }
    }
}

/// Something that can ask the user (the GTK panel, the CLI prompt, tests).
///
/// The agent loop calls [`confirm_step`] and [`review_step`], which carry the
/// whole [`Ask`]; by default they fall back to [`confirm`] and [`review`], so a
/// confirmer that only shows a card implements just those.
///
/// [`confirm_step`]: Confirmer::confirm_step
/// [`review_step`]: Confirmer::review_step
/// [`confirm`]: Confirmer::confirm
/// [`review`]: Confirmer::review
#[async_trait]
pub trait Confirmer: Send + Sync {
    async fn confirm(&self, worker: WorkerId, action: &Action) -> Decision;

    /// A step that is hard to undo, under `confirm = "risky"`. A UI may show a
    /// countdown that runs it unless cancelled; the default asks like [`confirm`].
    ///
    /// [`confirm`]: Confirmer::confirm
    async fn review(&self, worker: WorkerId, action: &Action, _reason: &str) -> Decision {
        self.confirm(worker, action).await
    }

    /// [`confirm`](Confirmer::confirm) with the step's context (`confirm =
    /// "every"`). The default ignores the context.
    async fn confirm_step(&self, ask: Ask<'_>) -> Decision {
        self.confirm(ask.worker, ask.action).await
    }

    /// [`review`](Confirmer::review) with the step's context (`confirm =
    /// "risky"`). The default ignores all but the reason.
    async fn review_step(&self, ask: Ask<'_>) -> Decision {
        self.review(ask.worker, ask.action, ask.reason.unwrap_or_default())
            .await
    }

    /// The assistant needs an app the user has hidden (`app` is its name). True
    /// shows it for this request. Only the user answers this, never the model; the
    /// default keeps it hidden.
    async fn reveal(&self, _worker: WorkerId, _app: &str) -> bool {
        false
    }

    /// Just before an input step that was not asked about runs (its
    /// `AgentEvent::Planned` said [`StepPlan::Runs`](crate::event::StepPlan)):
    /// `pause` is the pace's wait before input. The default waits exactly
    /// that; a voice may wait for the step's announcement to start instead.
    async fn before_input(&self, _worker: WorkerId, _action: &Action, pause: std::time::Duration) {
        tokio::time::sleep(pause).await;
    }

    /// Told each step's time once the step is over (after its `step N timing:`
    /// line), so the session can join them into the turn's `turn timing:` line.
    /// A wrapper must pass it on. The default ignores it.
    fn step_timed(&self, _worker: WorkerId, _times: &crate::timing::StepTimes) {}
}

/// Approves everything. Only used when `confirm_each_step` is off, and in tests.
pub struct AutoConfirm;

#[async_trait]
impl Confirmer for AutoConfirm {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        Decision::Run
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::risk::risk_level;

    fn step(json: &str) -> Action {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn an_ask_carries_the_risk_of_the_step_after_the_one_before() {
        let typed = step(r#"{"action":"type","text":"hello Bob"}"#);
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let ask = Ask::new(3, &enter, Some(&typed), None);
        assert_eq!(ask.worker, 3);
        assert_eq!(
            ask.previous.and_then(|p| p.text.as_deref()),
            Some("hello Bob")
        );
        assert_eq!(ask.reason, None);
        assert_eq!(ask.risk, risk_level(&enter, Some(&typed)));

        let pay = step(r#"{"action":"click","x":0.5,"y":0.5,"message":"Pay £20 to Tesco"}"#);
        let ask = Ask::new(0, &pay, None, Some("pays money"));
        assert_eq!(ask.risk, Risk::High);
        assert_eq!(ask.reason, Some("pays money"));
    }

    /// Only the old methods: the new ones fall back to them.
    struct CardOnly;

    #[async_trait]
    impl Confirmer for CardOnly {
        async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
            Decision::Skip
        }
        async fn review(&self, _: WorkerId, _: &Action, reason: &str) -> Decision {
            if reason == "held" {
                Decision::Stop
            } else {
                Decision::Run
            }
        }
    }

    #[tokio::test]
    async fn the_context_methods_fall_back_to_the_card_methods() {
        let click = step(r#"{"action":"click","x":0.5,"y":0.5}"#);
        let ask = |reason| Ask {
            worker: 0,
            action: &click,
            previous: None,
            reason,
            risk: Risk::Normal,
        };
        assert_eq!(CardOnly.confirm_step(ask(None)).await, Decision::Skip);
        assert_eq!(
            CardOnly.review_step(ask(Some("held"))).await,
            Decision::Stop
        );
        assert_eq!(CardOnly.review_step(ask(None)).await, Decision::Run);
        assert_eq!(
            AutoConfirm.review_step(ask(Some("held"))).await,
            Decision::Run
        );
    }
}
