//! Tasks the assistant chose the back desk for by itself: only where there is
//! one, and "no, do it here" brings that task, and no other, to his screen.

use cc_core::AgentEvent;
use cc_core::action::risk::Consent;
use cc_core::config::ConfirmPolicy;
use cc_core::event::WorkerId;
use cc_core::session::{Agent, AgentSettings, AutoConfirm, ToolBox};
use cc_core::testing::{MockDesktop, MockModel};
use cc_core::traits::{Desktop, Tool, ToolOutput};
use cc_core::workers::{
    AgentFactory, Asked, BACKGROUND_TOOL, Coordinator, HANDED_BASE, Where, is_background,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc::{self, UnboundedReceiver};

const FIND: &str = "find and download the latest FreeBSD ISO";
const DONE: &str = r#"{"action":"done","message":"Here it is."}"#;
const START: &str =
    r#"{"action":"tool","name":"background","args":{"request":"Download the FreeBSD ISO"}}"#;

/// Notes what the turn that calls it knows of his words.
#[derive(Clone, Default)]
struct Noted(Arc<Mutex<Vec<Asked>>>);

#[async_trait::async_trait]
impl Tool for Noted {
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
        self.0.lock().unwrap().push(asked.clone());
        Ok(ToolOutput::default())
    }
}

/// Agents that take `delay` over each of `replies`.
fn factory(replies: &'static [&'static str], delay: u64, tool: Noted) -> AgentFactory {
    Arc::new(move || Agent {
        model: Arc::new(
            MockModel::new(replies.iter().copied()).delayed(Duration::from_millis(delay)),
        ),
        desktop: Some(Arc::new(MockDesktop::default()) as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![Arc::new(tool.clone())]),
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
    })
}

/// A coordinator whose background tasks take a while, and what the foreground's
/// `background` tool was told.
fn desk() -> (Coordinator, UnboundedReceiver<AgentEvent>, Noted) {
    let (tx, rx) = mpsc::unbounded_channel();
    let noted = Noted::default();
    let coord = Coordinator::with_background(
        factory(&[START, DONE], 0, noted.clone()),
        Some(factory(&[DONE], 300, Noted::default())),
        tx,
    );
    (coord, rx, noted)
}

async fn until(rx: &mut UnboundedReceiver<AgentEvent>, last: AgentEvent) -> Vec<AgentEvent> {
    let mut seen = Vec::new();
    loop {
        let e = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .unwrap_or_else(|_| panic!("no {last:?} after {seen:?}"))
            .expect("channel open");
        seen.push(e);
        if seen.last() == Some(&last) {
            return seen;
        }
    }
}

fn prompts(events: &[AgentEvent], of: WorkerId) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Started { worker, prompt } if *worker == of => Some(prompt.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_chosen_task_runs_on_the_back_desk_or_not_at_all() {
    let (coord, mut rx, _) = desk();
    let handed = coord.start_chosen(FIND, Consent::FILE).expect("started");
    assert_eq!(handed.worker, HANDED_BASE);
    assert!(is_background(handed.worker) && !handed.waits);
    let worker = handed.worker;
    let events = until(&mut rx, AgentEvent::Finished { worker }).await;
    assert_eq!(prompts(&events, worker), [FIND]);
    // Without a back desk it would take his screen: nothing starts.
    let (tx, mut rx) = mpsc::unbounded_channel();
    let without = Coordinator::new(factory(&[DONE], 0, Noted::default()), tx);
    assert_eq!(without.start_chosen(FIND, Consent::FILE), None);
    assert_eq!(without.active_extras(), 0);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(rx.try_recv().is_err(), "nothing ran");
}

#[tokio::test]
async fn do_it_here_moves_the_task_to_his_screen() {
    for said in [
        "no, do it here",
        "No, do it on my screen please.",
        "do it here",
        "on my screen",
        "not in the background",
    ] {
        let (coord, mut rx, noted) = desk();
        let worker = coord.start_chosen(FIND, Consent::FILE).unwrap().worker;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(coord.bring_here(said), "{said}");
        let events = until(&mut rx, AgentEvent::Finished { worker: 0 }).await;
        let moved = prompts(&events, 0);
        assert_eq!(moved.len(), 1, "{said}: one new turn");
        assert!(moved[0].contains(FIND), "{said}: {moved:?}");
        // The task ended without a result, and nothing waits behind it.
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, AgentEvent::Reply { worker: w, .. } if *w == worker))
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(coord.background_pending(), 0, "{said}");
        // His words now say where, and still ask for the download.
        let asked = noted.0.lock().unwrap().clone();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].place(), Where::Here, "{said}");
        assert!(asked[0].wants_download(), "{said}");
    }
}

#[tokio::test]
async fn other_words_move_nothing() {
    let (coord, mut rx, _) = desk();
    assert!(!coord.bring_here("do it here"), "no task");
    let worker = coord.start_chosen(FIND, Consent::FILE).unwrap().worker;
    for said in [
        "",
        "no",
        "yes",
        "show me",
        "what's on my screen",
        "put the new folder here",
        "do it here tomorrow",
        "stop the background task",
    ] {
        assert!(!coord.bring_here(said), "{said}");
    }
    let events = until(&mut rx, AgentEvent::Finished { worker }).await;
    assert!(prompts(&events, 0).is_empty());
    assert!(events.contains(&AgentEvent::Reply {
        worker,
        text: "Here it is.".into()
    }));
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!coord.bring_here("do it here"), "it has ended");
}

/// The one that waits its turn is moved; the one he asked for goes on.
#[tokio::test]
async fn only_the_chosen_task_is_cancelled() {
    let (coord, mut rx, _) = desk();
    let his = coord.submit("in the background, find a flight");
    let chosen = coord.start_chosen(FIND, Consent::FILE).unwrap();
    assert!(chosen.waits);
    assert!(coord.bring_here("no, do it here"));
    let events = until(&mut rx, AgentEvent::Finished { worker: his }).await;
    assert!(events.contains(&AgentEvent::Reply {
        worker: his,
        text: "Here it is.".into()
    }));
    tokio::time::sleep(Duration::from_millis(400)).await;
    let mut later = events;
    while let Ok(e) = rx.try_recv() {
        later.push(e);
    }
    assert!(prompts(&later, chosen.worker).is_empty(), "never started");
    assert_eq!(prompts(&later, 0).len(), 1);
    assert_eq!(coord.background_pending(), 0);
}
