//! End-to-end tests of the agent loop against mock model, desktop and confirmer.

use cc_core::action::keys::{Key, Modifier};
use cc_core::action::{Button, Point};
use cc_core::session::{
    Agent, AgentSettings, AutoConfirm, CancelFlag, Confirmer, Decision, ToolBox,
};
use cc_core::testing::{DesktopCall, EchoTool, MockDesktop, MockModel, ScriptedConfirm};
use cc_core::traits::{Desktop, Tool};
use cc_core::workers::{AgentFactory, Coordinator};
use cc_core::{AgentEvent, CoreError};
use std::sync::Arc;
use tokio::sync::mpsc;

fn settings(actions: bool) -> AgentSettings {
    AgentSettings {
        screen_context: true,
        allow_actions: actions,
        confirm: cc_core::config::ConfirmPolicy::Every,
        pace: cc_core::Pace::Responsive,
        max_steps: 6,
        max_tokens: 256,
        background: false,
        by_context: false,
        stream: false,
        listener: false,
    }
}

fn agent(
    model: Arc<MockModel>,
    desktop: Arc<MockDesktop>,
    confirmer: Arc<dyn Confirmer>,
    s: AgentSettings,
) -> Agent {
    let tools: Vec<Arc<dyn Tool>> = vec![Arc::new(EchoTool)];
    Agent {
        model,
        desktop: Some(desktop as Arc<dyn Desktop>),
        tools: ToolBox::new(tools),
        confirmer,
        settings: s,
        history: Default::default(),
        context: None,
        privacy: None,
    }
}

async fn run(a: &mut Agent, request: &str) -> (Result<String, CoreError>, Vec<AgentEvent>) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let out = a.run_turn(0, request, &tx, &CancelFlag::new()).await;
    drop(tx);
    let mut events = Vec::new();
    while let Some(e) = rx.recv().await {
        events.push(e);
    }
    (out, events)
}

#[tokio::test]
async fn click_type_key_then_done() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":0.5,"y":0.25}"#,
        r#"{"action":"type","text":"hello"}"#,
        r#"{"action":"key","text":"ctrl+return"}"#,
        r#"{"action":"done","message":"Sent."}"#,
    ]));
    let desktop = Arc::new(MockDesktop::default());
    let mut a = agent(
        model.clone(),
        desktop.clone(),
        Arc::new(AutoConfirm),
        settings(true),
    );
    let (out, events) = run(&mut a, "send hello").await;
    assert_eq!(out.unwrap(), "Sent.");
    let calls = desktop.calls();
    assert!(calls.contains(&DesktopCall::Click(
        Point { x: 0.5, y: 0.25 },
        Button::Left,
        false
    )));
    assert!(calls.contains(&DesktopCall::Type("hello".into())));
    assert!(calls.iter().any(|c| matches!(c, DesktopCall::Key(ch)
        if ch.modifiers == vec![Modifier::Ctrl] && ch.key == Some(Key::Return))));
    assert_eq!(
        calls
            .iter()
            .filter(|c| **c == DesktopCall::Screenshot)
            .count(),
        4
    );
    // The model saw its earlier steps in later requests.
    let reqs = model.requests.lock().unwrap();
    assert!(reqs[3].user.contains("Already done this turn"));
    assert!(reqs[0].image.is_some());
    assert!(reqs[0].system.contains("\"click\""));
    assert!(matches!(
        events.last(),
        Some(AgentEvent::Finished { worker: 0 })
    ));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::Reply { text, .. } if text == "Sent."))
    );
}

#[tokio::test]
async fn input_refused_when_actions_disabled() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":0.5,"y":0.5}"#,
        r#"{"action":"point","x":0.5,"y":0.5,"message":"Click here"}"#,
    ]));
    let desktop = Arc::new(MockDesktop::default());
    let mut a = agent(
        model.clone(),
        desktop.clone(),
        Arc::new(AutoConfirm),
        settings(false),
    );
    let (out, events) = run(&mut a, "click it").await;
    assert_eq!(out.unwrap(), "Click here");
    assert!(
        !desktop
            .calls()
            .iter()
            .any(|c| matches!(c, DesktopCall::Click(..) | DesktopCall::Move(_)))
    );
    assert!(
        model.requests.lock().unwrap()[1]
            .user
            .contains("not allowed")
    );
    assert!(
        model.requests.lock().unwrap()[0]
            .system
            .contains("cannot send input")
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::Highlight { .. }))
    );
}

#[tokio::test]
async fn skip_and_stop_decisions() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":0.1,"y":0.1}"#,
        r#"{"action":"click","x":0.2,"y":0.2}"#,
    ]));
    let desktop = Arc::new(MockDesktop::default());
    let confirm = Arc::new(ScriptedConfirm::new([Decision::Skip, Decision::Stop]));
    let mut a = agent(model.clone(), desktop.clone(), confirm, settings(true));
    let (out, events) = run(&mut a, "do it").await;
    assert!(matches!(out, Err(CoreError::Cancelled)));
    assert!(
        !desktop
            .calls()
            .iter()
            .any(|c| matches!(c, DesktopCall::Click(..)))
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::Skipped { .. }))
    );
    assert!(
        model.requests.lock().unwrap()[1]
            .user
            .contains("skipped by the user")
    );
}

#[tokio::test]
async fn tool_result_is_fed_back() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"tool","name":"echo","args":{"text":"hi"}}"#,
        r#"{"action":"tool","name":"missing"}"#,
        r#"{"action":"done","message":"ok"}"#,
    ]));
    let mut a = agent(
        model.clone(),
        Arc::new(MockDesktop::default()),
        Arc::new(AutoConfirm),
        settings(false),
    );
    let (out, events) = run(&mut a, "echo").await;
    assert_eq!(out.unwrap(), "ok");
    let reqs = model.requests.lock().unwrap();
    assert!(reqs[1].user.contains("ok: echo hi"));
    assert!(reqs[2].user.contains("unknown tool; available: echo"));
    assert!(reqs[0].system.contains("- echo:"));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::ToolOutput { name, .. } if name == "echo"))
    );
}

#[tokio::test]
async fn invalid_replies_retry_then_fail() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":7,"y":0}"#,
        r#"{"action":"done","message":"recovered"}"#,
    ]));
    let mut a = agent(
        model.clone(),
        Arc::new(MockDesktop::default()),
        Arc::new(AutoConfirm),
        settings(true),
    );
    assert_eq!(run(&mut a, "x").await.0.unwrap(), "recovered");

    let bad = r#"{"action":"scroll","x":0.5,"y":0.5,"pixels":0}"#;
    let model = Arc::new(MockModel::new([bad, bad, bad]));
    let mut a = agent(
        model,
        Arc::new(MockDesktop::default()),
        Arc::new(AutoConfirm),
        settings(true),
    );
    assert!(matches!(
        run(&mut a, "x").await.0,
        Err(CoreError::InvalidAction(_))
    ));
}

#[tokio::test]
async fn step_limit_and_history() {
    let click = r#"{"action":"click","x":0.5,"y":0.5}"#;
    let model = Arc::new(MockModel::new(vec![click; 6]));
    let mut s = settings(true);
    s.confirm = cc_core::config::ConfirmPolicy::Never;
    let mut a = agent(
        model,
        Arc::new(MockDesktop::default()),
        Arc::new(AutoConfirm),
        s.clone(),
    );
    assert!(matches!(
        run(&mut a, "loop").await.0,
        Err(CoreError::StepLimit(6))
    ));

    let model = Arc::new(MockModel::new([
        r#"{"action":"done","message":"one"}"#,
        r#"{"action":"done","message":"two"}"#,
    ]));
    let mut a = agent(
        model.clone(),
        Arc::new(MockDesktop::default()),
        Arc::new(AutoConfirm),
        s,
    );
    run(&mut a, "first").await.0.unwrap();
    run(&mut a, "second").await.0.unwrap();
    let reqs = model.requests.lock().unwrap();
    assert_eq!(reqs[1].history.len(), 2);
    assert_eq!(reqs[1].history[1].text, "one");
}

#[tokio::test]
async fn no_screenshot_without_screen_context() {
    let model = Arc::new(MockModel::new([r#"{"action":"done","message":"hi"}"#]));
    let desktop = Arc::new(MockDesktop::default());
    let mut s = settings(true);
    s.screen_context = false;
    let mut a = agent(model.clone(), desktop.clone(), Arc::new(AutoConfirm), s);
    run(&mut a, "hello").await.0.unwrap();
    assert!(desktop.calls().is_empty());
    assert!(
        model.requests.lock().unwrap()[0]
            .system
            .contains("cannot see the screen")
    );
}

#[tokio::test]
async fn coordinator_runs_parallel_and_queued() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let factory: AgentFactory = Arc::new(|| {
        let model = Arc::new(MockModel::new([r#"{"action":"done","message":"ok"}"#; 4]));
        agent(
            model,
            Arc::new(MockDesktop::default()),
            Arc::new(AutoConfirm),
            settings(false),
        )
    });
    let coord = Coordinator::new(factory, tx);
    assert_eq!(coord.submit("what time is it"), 0);
    let extra = coord.submit("meanwhile draw a clock");
    assert!(extra > 0);
    let mut finished = std::collections::HashSet::new();
    while finished.len() < 2 {
        if let Some(AgentEvent::Finished { worker }) = rx.recv().await {
            finished.insert(worker);
        }
    }
    assert!(finished.contains(&0) && finished.contains(&extra));
}

/// Records which steps were sent for review, and refuses them.
#[derive(Default)]
struct RecordingReview(std::sync::Mutex<Vec<String>>);

#[async_trait::async_trait]
impl Confirmer for RecordingReview {
    async fn confirm(&self, _: cc_core::event::WorkerId, _: &cc_core::Action) -> Decision {
        panic!("risky policy must not ask for ordinary steps");
    }
    async fn review(
        &self,
        _: cc_core::event::WorkerId,
        action: &cc_core::Action,
        _reason: &str,
    ) -> Decision {
        self.0.lock().unwrap().push(action.label());
        Decision::Skip
    }
}

#[tokio::test]
async fn risky_policy_only_pauses_consequential_steps() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":0.5,"y":0.25,"message":"Focus the message box"}"#,
        r#"{"action":"type","text":"hello"}"#,
        r#"{"action":"key","text":"return"}"#,
        r#"{"action":"click","x":0.9,"y":0.9,"review":true,"message":"Send"}"#,
        r#"{"action":"done","message":"Left it for you to send."}"#,
    ]));
    let desktop = Arc::new(MockDesktop::default());
    let review = Arc::new(RecordingReview::default());
    let mut s = settings(true);
    s.confirm = cc_core::config::ConfirmPolicy::Risky;
    let mut a = agent(model, desktop.clone(), review.clone(), s);
    let (out, _) = run(&mut a, "draft hello").await;
    assert!(out.is_ok());
    // The click and the typing ran without asking; Enter-after-typing and the
    // flagged Send click were both reviewed (and skipped).
    let reviewed = review.0.lock().unwrap().clone();
    assert_eq!(reviewed, vec!["Press return", "Click at 90%, 90%"]);
    let calls = desktop.calls();
    assert!(calls.contains(&DesktopCall::Type("hello".into())));
    assert!(!calls.iter().any(|c| matches!(c, DesktopCall::Key(_))));
}

/// A finished visible task ends with an empty reply, so nothing is spoken.
#[tokio::test]
async fn visible_task_ends_with_silent_reply() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"key","text":"super+shift+right","message":"Move window"}"#,
        r#"{"action":"done","message":""}"#,
    ]));
    let desktop = Arc::new(MockDesktop::default());
    let mut a = agent(model, desktop, Arc::new(AutoConfirm), settings(true));
    let (out, events) = run(&mut a, "move this window to the other monitor").await;
    assert_eq!(out.unwrap(), "");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::Reply { text, .. } if text.is_empty()))
    );
}

#[tokio::test]
async fn a_spoken_line_rides_on_the_planned_step_and_empty_replies_are_emitted() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":0.5,"y":0.25,"say":"I'll add that to your notes."}"#,
        r#"{"action":"done","message":""}"#,
    ]));
    let desktop = Arc::new(MockDesktop::default());
    let mut a = agent(model, desktop, Arc::new(AutoConfirm), settings(true));
    let (out, events) = run(&mut a, "add a note").await;
    assert_eq!(out.unwrap(), "");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::Planned { action, .. }
        if action.say.as_deref() == Some("I'll add that to your notes.")))
    );
    // The narrator's "All done." fallback relies on seeing the empty reply.
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AgentEvent::Reply { text, .. } if text.is_empty()))
    );
}

struct Remembers;

#[async_trait::async_trait]
impl cc_core::traits::TurnContext for Remembers {
    async fn render(&self, request: &str) -> cc_core::traits::ContextParts {
        cc_core::traits::ContextParts {
            core: "Prefers tea".into(),
            matches: format!("- fits {request}\n"),
        }
    }
}

#[tokio::test]
async fn memory_and_the_time_reach_the_model() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"tool","name":"echo","args":{"text":"x"}}"#,
        r#"{"action":"done","message":"ok"}"#,
    ]));
    let mut a = agent(
        model.clone(),
        Arc::new(MockDesktop::default()),
        Arc::new(AutoConfirm),
        settings(false),
    );
    a.context = Some(Arc::new(Remembers));
    run(&mut a, "dinner").await.0.unwrap();
    let requests = model.requests.lock().unwrap();
    assert!(requests[0].system.ends_with("Prefers tea"));
    assert_eq!(requests[0].system, requests[1].system, "cacheable");
    for r in requests.iter() {
        assert!(r.user.starts_with("Now: "), "{}", r.user);
        assert!(r.user.contains("- fits dinner"));
    }
}

#[tokio::test]
async fn look_picks_a_monitor_for_the_rest_of_the_turn() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"look","monitor":2}"#,
        r#"{"action":"look","monitor":5}"#,
        r#"{"action":"click","x":0.5,"y":0.5}"#,
        r#"{"action":"highlight","x":0.0,"y":0.0,"width":0.5,"height":1.0,"message":"There"}"#,
        r#"{"action":"done","message":"next"}"#,
    ]));
    let desktop = Arc::new(MockDesktop::with_monitors(2));
    let mut s = settings(true);
    s.confirm = cc_core::config::ConfirmPolicy::Never;
    let mut a = agent(model.clone(), desktop.clone(), Arc::new(AutoConfirm), s);
    let (out, events) = run(&mut a, "read the right monitor").await;
    assert_eq!(out.unwrap(), "There");
    let shots: Vec<_> = desktop
        .calls()
        .into_iter()
        .filter(|c| matches!(c, DesktopCall::Screenshot | DesktopCall::ScreenshotOf(_)))
        .collect();
    assert_eq!(
        shots,
        [
            DesktopCall::Screenshot,
            DesktopCall::ScreenshotOf(2),
            DesktopCall::ScreenshotOf(2),
            DesktopCall::ScreenshotOf(2)
        ]
    );
    let requests = model.requests.lock().unwrap().clone();
    assert!(
        requests[0]
            .user
            .contains("The screenshot shows all of them.")
    );
    assert!(requests[1].user.contains("now showing monitor 2"));
    assert!(
        requests[1]
            .user
            .contains("The screenshot shows only monitor 2.")
    );
    assert!(requests[2].user.contains("no monitor 5; there are 2"));
    // The click lands in the middle of the right monitor: 75% across the desktop.
    assert!(events.iter().any(|e| matches!(e,
        AgentEvent::Planned { at: Some(p), action, .. } if action.action == cc_core::ActionKind::Click && p.x == 0.75)));
    // So does the highlight: the left half of the right monitor.
    assert!(events.iter().any(|e| matches!(e,
        AgentEvent::Highlight { rect, .. } if rect.x == 0.5 && rect.width == 0.25)));
    // The next request starts with every monitor again.
    let (_, _) = run(&mut a, "and now?").await;
    assert_eq!(desktop.calls().last(), Some(&DesktopCall::Screenshot));
}

#[tokio::test]
async fn annotate_draws_shapes_and_ends_the_turn() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"annotate","message":"Two steps.","shapes":[
            {"type":"arrow","x":0.2,"y":0.3,"to_x":0.4,"to_y":0.35,"label":"1"},
            {"type":"label","x":0.6,"y":0.1,"text":"2"}]}"#,
    ]));
    let desktop = Arc::new(MockDesktop::default());
    let mut a = agent(
        model,
        desktop.clone(),
        Arc::new(AutoConfirm),
        settings(false),
    );
    let (out, events) = run(&mut a, "how?").await;
    assert_eq!(out.unwrap(), "Two steps.");
    assert!(events.iter().any(
        |e| matches!(e, AgentEvent::Annotate { shapes, message, .. } if shapes.len() == 2 && message == "Two steps.")
    ));
    // Nothing is sent to the desktop.
    assert_eq!(desktop.calls(), [DesktopCall::Screenshot]);
}

// ---- apps the user has hidden ----

use cc_core::privacy::Policy;
use cc_core::testing::RevealConfirm;

fn hidden_setup(
    replies: &[&'static str],
    show: bool,
) -> (
    Agent,
    Arc<MockModel>,
    Arc<MockDesktop>,
    Arc<RevealConfirm>,
    Arc<Policy>,
) {
    let policy = Arc::new(Policy::new(&["org.signal.Signal".into()], None));
    let model = Arc::new(MockModel::new(replies.iter().copied()));
    let desktop = Arc::new(MockDesktop::with_hidden(
        policy.clone(),
        "org.signal.Signal.desktop",
        "Signal",
    ));
    let confirmer = Arc::new(RevealConfirm {
        show,
        ..RevealConfirm::default()
    });
    let mut s = settings(true);
    s.confirm = cc_core::config::ConfirmPolicy::Never;
    let mut a = agent(model.clone(), desktop.clone(), confirmer.clone(), s);
    a.privacy = Some(policy.clone());
    (a, model, desktop, confirmer, policy)
}

fn clicks(desktop: &MockDesktop) -> usize {
    desktop
        .calls()
        .iter()
        .filter(|c| matches!(c, DesktopCall::Click(..)))
        .count()
}

#[tokio::test]
async fn a_step_on_a_hidden_app_is_refused_and_the_model_is_told() {
    let (mut a, model, desktop, confirmer, _) = hidden_setup(
        &[
            r#"{"action":"click","x":0.2,"y":0.5}"#,
            r#"{"action":"type","text":"hi"}"#,
            r#"{"action":"click","x":0.8,"y":0.5}"#,
            r#"{"action":"done","message":"ok"}"#,
        ],
        false,
    );
    let (out, _) = run(&mut a, "tidy my desktop").await;
    assert_eq!(out.unwrap(), "ok");
    // Only the click on the visible half went through; nothing was typed.
    assert_eq!(clicks(&desktop), 1);
    assert!(
        !desktop
            .calls()
            .iter()
            .any(|c| matches!(c, DesktopCall::Type(_)))
    );
    // The user was asked once, not once per refused step.
    assert_eq!(*confirmer.asked.lock().unwrap(), ["Signal"]);
    let requests = model.requests.lock().unwrap();
    assert!(
        requests[0].user.contains("Hidden by the user"),
        "{}",
        requests[0].user
    );
    assert!(requests[0].user.contains("Signal"));
    assert!(
        requests[1]
            .user
            .contains("blocked: Signal is hidden by the user")
    );
    assert!(requests[2].user.matches("blocked: Signal").count() == 2);
}

#[tokio::test]
async fn allow_once_runs_the_step_and_ends_with_the_request() {
    let (mut a, model, desktop, confirmer, policy) = hidden_setup(
        &[
            r#"{"action":"click","x":0.2,"y":0.5}"#,
            r#"{"action":"done","message":"sent"}"#,
            r#"{"action":"click","x":0.2,"y":0.5}"#,
            r#"{"action":"done","message":"stuck"}"#,
        ],
        true,
    );
    let (out, _) = run(&mut a, "tidy my desktop").await;
    assert_eq!(out.unwrap(), "sent");
    assert_eq!(clicks(&desktop), 1, "the refused step ran after the allow");
    assert!(model.requests.lock().unwrap()[1].user.contains("-> ok"));
    // The request is over: hidden again.
    assert!(policy.is_hidden("org.signal.Signal", std::time::Instant::now()));
    // Next request: asked again. This time the answer is no.
    let (mut b, _, desktop, confirmer_b, _) = hidden_setup(
        &[
            r#"{"action":"click","x":0.2,"y":0.5}"#,
            r#"{"action":"done","message":"stuck"}"#,
        ],
        false,
    );
    let (out, _) = run(&mut b, "again").await;
    assert_eq!(out.unwrap(), "stuck");
    assert_eq!(clicks(&desktop), 0);
    assert_eq!(confirmer.asked.lock().unwrap().len(), 1);
    assert_eq!(confirmer_b.asked.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_request_that_names_the_hidden_app_asks_before_the_first_look() {
    let (mut a, model, _, confirmer, policy) =
        hidden_setup(&[r#"{"action":"done","message":"read it"}"#], true);
    let (out, _) = run(&mut a, "what did Sam say in Signal?").await;
    assert_eq!(out.unwrap(), "read it");
    assert_eq!(*confirmer.asked.lock().unwrap(), ["Signal"]);
    // Allowed before the screenshot, so nothing is listed as hidden.
    assert!(
        !model.requests.lock().unwrap()[0]
            .user
            .contains("Hidden by the user")
    );
    assert!(policy.is_hidden("org.signal.Signal", std::time::Instant::now()));
}

#[tokio::test]
async fn an_allow_ends_even_when_the_request_fails() {
    let (mut a, _, _, _, policy) = hidden_setup(&[], true);
    let (out, _) = run(&mut a, "open signal").await;
    assert!(out.is_err(), "the mock model has no replies");
    assert!(policy.is_hidden("org.signal.Signal", std::time::Instant::now()));
}

#[tokio::test]
async fn a_lone_step_allow_is_timed() {
    let (a, _, desktop, _, policy) = hidden_setup(&[], true);
    let (tx, _rx) = mpsc::unbounded_channel();
    let action = cc_core::action::parse_action(r#"{"action":"click","x":0.2,"y":0.5}"#).unwrap();
    let out = a.perform(0, action, &tx, &CancelFlag::new()).await.unwrap();
    assert_eq!(out, "ok");
    assert_eq!(clicks(&desktop), 1);
    let now = std::time::Instant::now();
    assert!(!policy.is_hidden("org.signal.Signal", now));
    assert!(policy.is_hidden(
        "org.signal.Signal",
        now + std::time::Duration::from_secs(301)
    ));
}
