//! Without a back desk, assistants share his desktop and keyboard: what one
//! typed, another one's Enter would send, so no turn that ran beside another
//! takes a line for empty.
//!
//! Unix only: on Windows the rule is off and every Enter after typing asks.
#![cfg(not(windows))]

use async_trait::async_trait;
use cc_core::config::ConfirmPolicy;
use cc_core::event::{StepPlan, WorkerId};
use cc_core::session::{Agent, AgentSettings, Confirmer, Decision, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::{Desktop, Tool, ToolOutput};
use cc_core::workers::{AgentFactory, Coordinator};
use cc_core::{Action, ActionKind, AgentEvent};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

/// Opens a terminal, slowly enough for another assistant to start.
struct SlowTerminal;

#[async_trait]
impl Tool for SlowTerminal {
    fn name(&self) -> &'static str {
        "open_app"
    }
    fn usage(&self) -> &'static str {
        "opens it"
    }
    async fn run(&self, _: serde_json::Value) -> cc_core::Result<ToolOutput> {
        tokio::time::sleep(Duration::from_millis(300)).await;
        Ok(ToolOutput {
            message: "Launched Terminal".into(),
            ..ToolOutput::default()
        })
    }
}

struct Yes;

#[async_trait]
impl Confirmer for Yes {
    async fn confirm(&self, _: WorkerId, _: &Action) -> Decision {
        Decision::Run
    }
}

fn factory() -> AgentFactory {
    Arc::new(|| Agent {
        model: Arc::new(MockModel::new([
            r#"{"action":"tool","name":"open_app","args":{"name":"Terminal"}}"#,
            r#"{"action":"type","text":"ls"}"#,
            r#"{"action":"key","text":"return"}"#,
            r#"{"action":"done","message":"hi"}"#,
        ])),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![Arc::new(SlowTerminal)]),
        confirmer: Arc::new(Yes),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm: ConfirmPolicy::Risky,
            pace: cc_core::Pace::Responsive,
            ..AgentSettings::default()
        },
        history: Default::default(),
        context: None,
        privacy: None,
    })
}

/// What each turn's Enter was announced as, once `turns` have finished.
async fn enters(
    rx: &mut mpsc::UnboundedReceiver<AgentEvent>,
    turns: usize,
) -> Vec<(WorkerId, StepPlan)> {
    let (mut out, mut finished) = (Vec::new(), 0);
    while finished < turns {
        let e = tokio::time::timeout(Duration::from_secs(20), rx.recv())
            .await
            .expect("timed out")
            .expect("channel open");
        match e {
            AgentEvent::Finished { .. } => finished += 1,
            AgentEvent::Planned {
                worker,
                action,
                plan,
                ..
            } if action.action == ActionKind::Key => out.push((worker, plan)),
            _ => {}
        }
    }
    out.sort_by_key(|(w, _)| *w);
    out
}

#[tokio::test]
async fn alone_a_turn_only_looks() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(), tx);
    coord.submit("list my files");
    assert_eq!(enters(&mut rx, 1).await, [(0, StepPlan::Runs)]);
}

#[tokio::test]
async fn an_assistant_that_starts_meanwhile_makes_both_ask() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(), tx);
    coord.submit("list my files");
    tokio::time::sleep(Duration::from_millis(100)).await;
    let extra = coord.submit("meanwhile list my pictures");
    assert!(extra > 0);
    let want = [(0, StepPlan::Asked), (extra, StepPlan::Asked)];
    assert_eq!(enters(&mut rx, 2).await, want);
}

#[tokio::test]
async fn a_turn_that_starts_beside_one_asks() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(), tx);
    let extra = coord.submit("meanwhile list my pictures");
    coord.submit("list my files");
    let want = [(0, StepPlan::Asked), (extra, StepPlan::Asked)];
    assert_eq!(enters(&mut rx, 2).await, want);
}
