//! `Coordinator::submit_foreground`: whether a request became a new turn of the
//! primary assistant (the voice's timing stamps belong only to such a turn).

use cc_core::AgentEvent;
use cc_core::session::{Agent, AutoConfirm, ToolBox};
use cc_core::testing::MockModel;
use cc_core::workers::{AgentFactory, Coordinator};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

/// Every agent answers once after `delay_ms`, so a turn stays busy meanwhile.
fn factory(delay_ms: u64) -> AgentFactory {
    Arc::new(move || Agent {
        model: Arc::new(
            MockModel::new([r#"{"action":"done","message":"done"}"#])
                .delayed(Duration::from_millis(delay_ms)),
        ),
        desktop: None,
        tools: ToolBox::new(Vec::new()),
        confirmer: Arc::new(AutoConfirm),
        settings: Default::default(),
        history: Default::default(),
        context: None,
        privacy: None,
    })
}

async fn started(rx: &mut mpsc::UnboundedReceiver<AgentEvent>) -> usize {
    loop {
        let e = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .expect("an event")
            .expect("channel open");
        if let AgentEvent::Started { worker, .. } = e {
            return worker;
        }
    }
}

#[tokio::test]
async fn a_plain_request_is_a_new_foreground_turn() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(0), tx);
    assert!(coord.submit_foreground("open my email"));
    assert_eq!(started(&mut rx).await, 0);
}

#[tokio::test]
async fn a_background_request_is_not() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(0), tx);
    assert!(!coord.submit_foreground("in the background, check my email"));
}

#[tokio::test]
async fn an_intercepted_request_is_not() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(0), tx);
    coord.set_interceptor(Arc::new(|_: &str| true));
    assert!(!coord.submit_foreground("talk slower"));
}

#[tokio::test]
async fn steering_or_stopping_the_running_turn_is_not() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let coord = Coordinator::new(factory(800), tx);
    assert!(coord.submit_foreground("find a recipe"));
    assert_eq!(started(&mut rx).await, 0);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        !coord.submit_foreground("no, the other site"),
        "a steering note"
    );
    assert!(!coord.submit_foreground("stop"), "a stop word");
}
