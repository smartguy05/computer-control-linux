//! What the agent tells about a step before it runs (`AgentEvent::Planned`'s
//! `plan`): whether it will be asked about, refused, or simply run, decided by
//! the agent with the same step before it that the question uses; and the
//! `Confirmer::before_input` hook every step that runs unasked goes through.

use async_trait::async_trait;
use cc_core::config::ConfirmPolicy;
use cc_core::event::StepPlan;
use cc_core::session::{Agent, AgentSettings, Ask, CancelFlag, Confirmer, Decision, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::Desktop;
use cc_core::{Action, AgentEvent};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

/// Runs every step and records what it was asked and told.
#[derive(Default)]
struct Recording {
    asked: Mutex<Vec<String>>,
    before: Mutex<Vec<(String, Duration)>>,
}

fn label(action: &Action) -> String {
    action.message.clone().unwrap_or_else(|| action.summary())
}

#[async_trait]
impl Confirmer for Recording {
    async fn confirm(&self, _: usize, action: &Action) -> Decision {
        self.asked.lock().unwrap().push(label(action));
        Decision::Run
    }
    async fn review_step(&self, ask: Ask<'_>) -> Decision {
        self.asked.lock().unwrap().push(label(ask.action));
        Decision::Run
    }
    async fn before_input(&self, _: usize, action: &Action, pause: Duration) {
        self.before.lock().unwrap().push((label(action), pause));
    }
}

fn agent(
    replies: Vec<&'static str>,
    confirm: ConfirmPolicy,
    actions: bool,
) -> (Agent, Arc<Recording>) {
    let confirmer = Arc::new(Recording::default());
    let a = Agent {
        model: Arc::new(MockModel::new(replies)),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![]),
        confirmer: confirmer.clone(),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: actions,
            confirm,
            pace: cc_core::Pace::Guided,
            max_steps: 6,
            ..AgentSettings::default()
        },
        history: Default::default(),
        context: None,
        privacy: None,
    };
    (a, confirmer)
}

async fn plans(a: &mut Agent) -> Vec<(String, StepPlan)> {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let _ = a.run_turn(0, "do it", &tx, &CancelFlag::new()).await;
    drop(tx);
    let mut out = Vec::new();
    while let Some(e) = rx.recv().await {
        if let AgentEvent::Planned { action, plan, .. } = e {
            out.push((label(&action), plan));
        }
    }
    out
}

const TYPE_BODY: &str =
    r#"{"action":"type","text":"Dear Bob, see you on Friday.","message":"Type the email"}"#;
const ENTER: &str = r#"{"action":"key","text":"return","message":"Press Enter"}"#;
const DONE: &str = r#"{"action":"done","message":"Sent."}"#;

#[tokio::test]
async fn the_plan_says_which_steps_are_asked_about() {
    let (mut a, rec) = agent(
        vec![
            r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Reply"}"#,
            r#"{"action":"click","x":0.5,"y":0.5,"message":"Send the email","review":true}"#,
            DONE,
        ],
        ConfirmPolicy::Risky,
        true,
    );
    let plans = plans(&mut a).await;
    assert_eq!(
        plans,
        [
            ("Click Reply".into(), StepPlan::Runs),
            ("Send the email".into(), StepPlan::Asked),
            ("Sent.".into(), StepPlan::Runs),
        ]
    );
    assert_eq!(*rec.asked.lock().unwrap(), ["Send the email"]);
}

#[tokio::test]
async fn the_plan_follows_the_agents_own_step_before_after_an_invalid_reply() {
    // Enter after typing is reviewed; after an invalid reply in between, the
    // step before is that reply, and the agent does not ask. The plan must
    // say what the agent does, so the step is announced instead.
    let (mut a, rec) = agent(
        vec![TYPE_BODY, r#"{"action":"fly"}"#, ENTER, DONE],
        ConfirmPolicy::Risky,
        true,
    );
    let plans = plans(&mut a).await;
    let asked = rec.asked.lock().unwrap().clone();
    for (step, plan) in &plans {
        assert_eq!(
            *plan == StepPlan::Asked,
            asked.contains(step),
            "{step}: plan {plan:?}, asked {asked:?}"
        );
    }
    assert!(
        plans.contains(&("Press Enter".into(), StepPlan::Runs)),
        "{plans:?}"
    );
}

#[tokio::test]
async fn a_refused_step_is_planned_as_refused() {
    let card = r#"{"action":"type","text":"4111 1111 1111 1111","message":"Type the card number"}"#;
    let (mut a, rec) = agent(vec![card, DONE], ConfirmPolicy::Never, true);
    let planned = plans(&mut a).await;
    assert_eq!(planned[0].1, StepPlan::Refused, "{planned:?}");
    assert!(
        rec.before.lock().unwrap().is_empty(),
        "nothing typed, nothing announced"
    );
    // Input turned off: nothing will run either.
    let (mut a, _) = agent(vec![ENTER, DONE], ConfirmPolicy::Never, false);
    assert_eq!(plans(&mut a).await[0].1, StepPlan::Refused);
}

#[tokio::test]
async fn each_step_that_runs_unasked_goes_through_before_input_with_the_pace() {
    let (mut a, rec) = agent(
        vec![
            r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Reply"}"#,
            r#"{"action":"click","x":0.5,"y":0.5,"message":"Send the email","review":true}"#,
            DONE,
        ],
        ConfirmPolicy::Risky,
        true,
    );
    plans(&mut a).await;
    assert_eq!(
        *rec.before.lock().unwrap(),
        [(
            "Click Reply".to_string(),
            cc_core::Pace::Guided.before_input()
        )],
        "the asked step only pauses; the unasked one is handed to the confirmer"
    );
}
