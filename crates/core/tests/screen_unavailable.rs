//! A turn while the screen cannot be seen (the computer is locked, a permission
//! prompt is up; C8). Before, every turn with `screen_context` failed at its
//! first screenshot, even "what time is it". Now the step goes on without a
//! picture and the user message says why; a request that needs the screen ends
//! after one refused input with the block as its error (no input is sent, no
//! approval is asked, no spinning to `max_steps`). Ordinary capture errors and
//! hidden apps are unchanged, and the system prompt does not depend on it.

use async_trait::async_trait;
use cc_core::session::ToolBox;
use cc_core::session::{Agent, AgentSettings, Ask, AutoConfirm, CancelFlag, Confirmer, Decision};
use cc_core::testing::{EchoTool, MockDesktop, MockModel};
use cc_core::traits::{Desktop, Tool, ToolOutput};
use cc_core::{Action, AgentEvent, CoreError, ScreenBlock};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::mpsc;

const DONE: &str = r#"{"action":"done","message":"It's five past two."}"#;
const CLICK: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Open the mail"}"#;
const TYPE: &str = r#"{"action":"type","text":"hello"}"#;
const KEY: &str = r#"{"action":"key","text":"ctrl+l"}"#;
const ECHO: &str = r#"{"action":"tool","name":"echo","args":{"text":"hi"}}"#;
const UNLOCK: &str = r#"{"action":"tool","name":"unlock","args":{}}"#;

/// The Windows desktop's refusals before it switches to the variant.
const WIN_LOCKED: &str =
    "locked: the computer is locked, so ccwin cannot see or use the screen until it is unlocked";
const WIN_SECURE: &str = "secure desktop: Windows is asking for permission. That needs a helper.";

const LOCKED_NOTE: &str = "The screen cannot be seen right now: the computer is locked.";

fn settings(max_steps: usize) -> AgentSettings {
    AgentSettings {
        screen_context: true,
        allow_actions: true,
        confirm: cc_core::config::ConfirmPolicy::Never,
        pace: cc_core::Pace::Responsive,
        max_steps,
        max_tokens: 256,
        background: false,
        by_context: false,
        stream: false,
        listener: false,
    }
}

fn agent(model: Arc<MockModel>, desktop: Arc<MockDesktop>, tools: Vec<Arc<dyn Tool>>) -> Agent {
    Agent {
        model,
        desktop: Some(desktop as Arc<dyn Desktop>),
        tools: ToolBox::new(tools),
        confirmer: Arc::new(AutoConfirm),
        settings: settings(6),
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

fn user(model: &MockModel, n: usize) -> String {
    model.requests.lock().unwrap()[n].user.clone()
}

fn has_image(model: &MockModel, n: usize) -> bool {
    model.requests.lock().unwrap()[n].image.is_some()
}

fn screens(events: &[AgentEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, AgentEvent::Screen { .. }))
        .count()
}

/// A tool that unlocks the mock desktop (the user unlocked it meanwhile).
struct Unlock(Arc<MockDesktop>);

#[async_trait]
impl Tool for Unlock {
    fn name(&self) -> &'static str {
        "unlock"
    }
    fn usage(&self) -> &'static str {
        "test only"
    }
    async fn run(&self, _args: serde_json::Value) -> cc_core::Result<ToolOutput> {
        self.0.set_blocked(None);
        Ok(ToolOutput {
            message: "unlocked".into(),
            ..ToolOutput::default()
        })
    }
}

/// Approves everything and counts how often it was asked.
#[derive(Default)]
struct Counting(AtomicUsize);

#[async_trait]
impl Confirmer for Counting {
    async fn confirm(&self, _: usize, _: &Action) -> Decision {
        self.0.fetch_add(1, Ordering::SeqCst);
        Decision::Run
    }
    async fn confirm_step(&self, _: Ask<'_>) -> Decision {
        self.0.fetch_add(1, Ordering::SeqCst);
        Decision::Run
    }
    async fn review_step(&self, _: Ask<'_>) -> Decision {
        self.0.fetch_add(1, Ordering::SeqCst);
        Decision::Run
    }
}

#[tokio::test]
async fn a_request_that_needs_no_screen_is_answered_while_locked() {
    let model = Arc::new(MockModel::new([DONE]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let mut a = agent(model.clone(), desktop.clone(), vec![]);
    let (out, events) = run(&mut a, "what time is it").await;
    assert_eq!(out.unwrap(), "It's five past two.");
    assert!(!has_image(&model, 0), "no picture this step");
    let text = user(&model, 0);
    assert_eq!(text.matches(LOCKED_NOTE).count(), 1, "{text}");
    assert!(text.ends_with("User request: what time is it"), "{text}");
    assert_eq!(screens(&events), 0);
    assert!(
        !events.iter().any(|e| matches!(e, AgentEvent::Error { .. })),
        "{events:?}"
    );
    assert!(desktop.calls().is_empty(), "{:?}", desktop.calls());
}

#[tokio::test]
async fn a_permission_prompt_says_so() {
    let model = Arc::new(MockModel::new([DONE]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::PermissionPrompt));
    let mut a = agent(model.clone(), desktop, vec![]);
    run(&mut a, "what time is it").await.0.unwrap();
    assert!(
        user(&model, 0).contains(&ScreenBlock::PermissionPrompt.note()),
        "{}",
        user(&model, 0)
    );
    assert!(!user(&model, 0).contains(LOCKED_NOTE));
}

#[tokio::test]
async fn tools_that_need_no_screen_still_run_while_locked() {
    let model = Arc::new(MockModel::new([ECHO, DONE]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let mut a = agent(model.clone(), desktop, vec![Arc::new(EchoTool)]);
    let (out, _) = run(&mut a, "what is 7 times 8").await;
    assert_eq!(out.unwrap(), "It's five past two.");
    assert_eq!(model.calls(), 2);
    for n in 0..2 {
        assert!(!has_image(&model, n));
        assert!(user(&model, n).contains(LOCKED_NOTE), "{}", user(&model, n));
    }
    assert!(user(&model, 1).contains("echo hi"), "{}", user(&model, 1));
}

#[tokio::test]
async fn a_request_that_needs_the_screen_ends_with_the_lock_after_one_refusal() {
    // A model that keeps trying to click: the refusal is fed back once, the
    // second try ends the turn (not max_steps of the same).
    let model = Arc::new(MockModel::new([CLICK; 6]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let mut a = agent(model.clone(), desktop.clone(), vec![]);
    let (out, events) = run(&mut a, "open my email").await;
    let err = out.unwrap_err();
    assert_eq!(err.screen_block(), Some(ScreenBlock::Locked), "{err}");
    assert_eq!(model.calls(), 2, "one refusal fed back, then the end");
    let second = user(&model, 1);
    let done = second
        .split("Already done this turn:")
        .nth(1)
        .unwrap_or_else(|| panic!("the refusal is fed back: {second}"));
    assert!(done.contains("the computer is locked"), "{second}");
    assert!(
        desktop.calls().is_empty(),
        "no input sent: {:?}",
        desktop.calls()
    );
    // The session words its failure from the event's text.
    let message = events
        .iter()
        .find_map(|e| match e {
            AgentEvent::Error { message, .. } => Some(message.clone()),
            _ => None,
        })
        .expect("an error event");
    assert_eq!(ScreenBlock::in_message(&message), Some(ScreenBlock::Locked));
    // A follow-up turn knows why it did not finish.
    let last = a.history.turns().last().expect("the turn is remembered");
    assert!(
        format!("{last:?}").contains("the computer is locked"),
        "{last:?}"
    );
}

#[tokio::test]
async fn different_input_steps_end_the_same_way() {
    // Not the same step three times, so the repeat note would never catch it.
    let model = Arc::new(MockModel::new([CLICK, TYPE, KEY, CLICK, TYPE, KEY]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let mut a = agent(model.clone(), desktop.clone(), vec![]);
    let err = run(&mut a, "write to Sarah").await.0.unwrap_err();
    assert_eq!(err.screen_block(), Some(ScreenBlock::Locked), "{err}");
    assert_eq!(model.calls(), 2);
    assert!(desktop.calls().is_empty(), "{:?}", desktop.calls());
}

#[tokio::test]
async fn no_approval_is_asked_for_a_step_that_cannot_run() {
    let model = Arc::new(MockModel::new([CLICK, CLICK]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let confirmer = Arc::new(Counting::default());
    let mut a = agent(model.clone(), desktop, vec![]);
    a.confirmer = confirmer.clone();
    a.settings.confirm = cc_core::config::ConfirmPolicy::Every;
    let err = run(&mut a, "open my email").await.0.unwrap_err();
    assert_eq!(err.screen_block(), Some(ScreenBlock::Locked), "{err}");
    assert_eq!(confirmer.0.load(Ordering::SeqCst), 0, "nothing asked");
}

#[tokio::test]
async fn once_unlocked_the_next_step_sees_the_screen() {
    let model = Arc::new(MockModel::new([UNLOCK, DONE]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let mut a = agent(
        model.clone(),
        desktop.clone(),
        vec![Arc::new(Unlock(desktop.clone()))],
    );
    let (out, events) = run(&mut a, "what is on my screen").await;
    out.unwrap();
    assert!(!has_image(&model, 0) && user(&model, 0).contains(LOCKED_NOTE));
    assert!(has_image(&model, 1), "the screen is seen again");
    assert!(
        !user(&model, 1).contains("cannot be seen"),
        "{}",
        user(&model, 1)
    );
    assert_eq!(screens(&events), 1);
}

#[tokio::test]
async fn the_system_prompt_does_not_depend_on_the_lock() {
    let seen = Arc::new(MockModel::new([DONE]));
    let mut a = agent(seen.clone(), Arc::new(MockDesktop::default()), vec![]);
    run(&mut a, "what time is it").await.0.unwrap();
    let unseen = Arc::new(MockModel::new([DONE]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let mut b = agent(unseen.clone(), desktop, vec![]);
    run(&mut b, "what time is it").await.0.unwrap();
    let system = |m: &MockModel| m.requests.lock().unwrap()[0].system.clone();
    assert_eq!(system(&seen), system(&unseen));
    assert!(!system(&unseen).contains(LOCKED_NOTE));
}

#[tokio::test]
async fn the_legacy_windows_texts_are_treated_the_same() {
    for (text, reason) in [
        (WIN_LOCKED, ScreenBlock::Locked),
        (WIN_SECURE, ScreenBlock::PermissionPrompt),
    ] {
        let model = Arc::new(MockModel::new([DONE]));
        let desktop = Arc::new(MockDesktop::with_capture_error(text));
        let mut a = agent(model.clone(), desktop, vec![]);
        let (out, _) = run(&mut a, "what time is it").await;
        assert_eq!(out.unwrap(), "It's five past two.", "{text}");
        assert!(!has_image(&model, 0));
        assert!(
            user(&model, 0).contains(&reason.note()),
            "{text}: {}",
            user(&model, 0)
        );
        // The desktop's own words stay out of the model's message.
        assert!(!user(&model, 0).contains("ccwin"), "{}", user(&model, 0));
    }
}

#[tokio::test]
async fn an_ordinary_capture_error_still_fails_the_turn() {
    let model = Arc::new(MockModel::new([DONE]));
    let desktop = Arc::new(MockDesktop::with_capture_error(
        "screencast: the PipeWire stream ended",
    ));
    let mut a = agent(model.clone(), desktop, vec![]);
    let err = run(&mut a, "what time is it").await.0.unwrap_err();
    assert!(
        matches!(&err, CoreError::Desktop(m) if m.contains("PipeWire")),
        "{err:?}"
    );
    assert_eq!(
        model.calls(),
        0,
        "as before: no step without its screenshot"
    );
}

#[tokio::test]
async fn pointing_at_the_screen_is_refused_the_same_way() {
    // Pointing would end the turn with a guess at what is on the screen.
    const POINT: &str = r#"{"action":"point","x":0.5,"y":0.5,"message":"Here"}"#;
    let model = Arc::new(MockModel::new([POINT, DONE]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let mut a = agent(model.clone(), desktop, vec![]);
    let (out, events) = run(&mut a, "where is the mail").await;
    assert_eq!(out.unwrap(), "It's five past two.");
    assert!(user(&model, 1).contains("refused: the screen cannot be seen"));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, AgentEvent::Reply { text, .. } if text == "Here")),
        "{events:?}"
    );
}

#[tokio::test]
async fn input_refused_by_a_locked_desktop_ends_the_same_way_without_screenshots() {
    // screen_context off: no screenshot tells the loop, the desktop's refusal does.
    let model = Arc::new(MockModel::new([CLICK; 6]));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let mut a = agent(model.clone(), desktop.clone(), vec![]);
    a.settings.screen_context = false;
    let err = run(&mut a, "open my email").await.0.unwrap_err();
    assert_eq!(err.screen_block(), Some(ScreenBlock::Locked), "{err}");
    assert_eq!(model.calls(), 2);
    assert!(user(&model, 1).contains("the computer is locked"));
    assert!(desktop.calls().is_empty(), "{:?}", desktop.calls());
}

#[tokio::test]
async fn a_live_voice_step_while_locked_is_told_why() {
    let model = Arc::new(MockModel::new(Vec::<&str>::new()));
    let desktop = Arc::new(MockDesktop::with_blocked(ScreenBlock::Locked));
    let a = agent(model, desktop.clone(), vec![]);
    let (tx, _rx) = mpsc::unbounded_channel();
    let click: Action = serde_json::from_str(CLICK).unwrap();
    let out = a.perform(0, click, &tx, &CancelFlag::new()).await.unwrap();
    assert!(out.contains("the computer is locked"), "{out}");
    assert!(desktop.calls().is_empty());
}
