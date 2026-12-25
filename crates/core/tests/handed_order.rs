//! A task a turn hands to the background begins once that turn has told it: its
//! first event comes after the tool's output, whatever thread is faster, so no
//! listener sees (or says) the task's end before its start.

use cc_core::AgentEvent;
use cc_core::config::ConfirmPolicy;
use cc_core::session::{Agent, AgentSettings, AutoConfirm, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::{Desktop, Tool, ToolOutput};
use cc_core::workers::{AgentFactory, Asked, BACKGROUND_TOOL, Coordinator};
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;
use tokio::sync::mpsc;

const START: &str =
    r#"{"action":"tool","name":"background","args":{"request":"Download the FreeBSD ISO"}}"#;
const DONE: &str = r#"{"action":"done","message":"Here it is."}"#;

/// Hands a task over, then returns only once that task asked its model (or
/// clearly waits for this turn).
struct HandsOver {
    coordinator: OnceLock<Weak<Coordinator>>,
    /// Shared by the turn and its task.
    model: Arc<MockModel>,
    chosen: bool,
}

#[async_trait::async_trait]
impl Tool for HandsOver {
    fn name(&self) -> &'static str {
        BACKGROUND_TOOL
    }
    fn usage(&self) -> &'static str {
        ""
    }
    async fn run(&self, _: serde_json::Value) -> cc_core::Result<ToolOutput> {
        unreachable!("run_for is used")
    }
    async fn run_for(&self, _: serde_json::Value, asked: &Asked) -> cc_core::Result<ToolOutput> {
        let c = self.coordinator.get().and_then(Weak::upgrade).unwrap();
        let handed = if self.chosen {
            c.start_chosen("find the FreeBSD ISO", asked.consent())
        } else {
            c.start_background("find the FreeBSD ISO", asked.consent())
        };
        handed.expect("started");
        let begun = async {
            while self.model.calls() < 2 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let _ = tokio::time::timeout(Duration::from_millis(500), begun).await;
        Ok(ToolOutput {
            finish: true,
            ..ToolOutput::default()
        })
    }
}

#[tokio::test]
async fn a_handed_task_begins_after_its_turn_told_it() {
    for (case, back, chosen) in [
        ("chosen by the assistant", true, true),
        ("asked for, on the back desk", true, false),
        ("asked for, beside him", false, false),
    ] {
        let model = Arc::new(MockModel::new([START, DONE]));
        let tool = Arc::new(HandsOver {
            coordinator: OnceLock::new(),
            model: model.clone(),
            chosen,
        });
        let handed = tool.clone();
        let factory: AgentFactory = Arc::new(move || Agent {
            model: model.clone(),
            desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
            tools: ToolBox::new(vec![tool.clone()]),
            confirmer: Arc::new(AutoConfirm),
            settings: AgentSettings {
                screen_context: true,
                allow_actions: true,
                confirm: ConfirmPolicy::Never,
                max_steps: 4,
                ..AgentSettings::default()
            },
            history: Default::default(),
            context: None,
            privacy: None,
        });
        let (tx, mut rx) = mpsc::unbounded_channel();
        let background = back.then(|| factory.clone());
        let coordinator = Arc::new(Coordinator::with_background(factory, background, tx));
        let _ = handed.coordinator.set(Arc::downgrade(&coordinator));
        coordinator.submit("find the FreeBSD ISO");
        let (mut events, mut ended) = (Vec::new(), 0);
        while ended < 2 {
            let e = tokio::time::timeout(Duration::from_secs(5), rx.recv())
                .await
                .unwrap_or_else(|_| panic!("{case}: only {events:?}"))
                .expect("channel open");
            ended += usize::from(matches!(e, AgentEvent::Finished { .. }));
            events.push(e);
        }
        let told = events
            .iter()
            .position(|e| matches!(e, AgentEvent::ToolOutput { worker: 0, .. }));
        let begun = events.iter().position(|e| e.worker() != 0);
        assert!(told.is_some() && told < begun, "{case}: {events:?}");
    }
}
