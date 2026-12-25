//! Typed secrets in the agent loop (SPEC §5.4): a card number never reaches
//! the desktop, an event, a caption, speech or the model's step history,
//! whichever field the model put it in, and splitting it over several typing
//! steps does not get it through.

use cc_core::config::ConfirmPolicy;
use cc_core::event::AgentEvent;
use cc_core::session::{Agent, AgentSettings, AutoConfirm, CancelFlag, ToolBox};
use cc_core::testing::{DesktopCall, MockDesktop, MockModel};
use cc_core::traits::Desktop;
use std::sync::Arc;
use tokio::sync::mpsc;

fn agent(model: Arc<MockModel>, desktop: Arc<MockDesktop>) -> Agent {
    Agent {
        model,
        desktop: Some(desktop as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![]),
        confirmer: Arc::new(AutoConfirm),
        settings: AgentSettings {
            screen_context: true,
            allow_actions: true,
            confirm: ConfirmPolicy::Never,
            pace: cc_core::Pace::Responsive,
            max_steps: 12,
            max_tokens: 256,
            background: false,
            by_context: false,
            stream: false,
            listener: false,
        },
        history: Default::default(),
        context: None,
        privacy: None,
    }
}

async fn run(steps: &[&str]) -> (Arc<MockModel>, Arc<MockDesktop>, Vec<AgentEvent>) {
    run_with(steps, None).await
}

/// As [`run`]; with `Some(chars)` the answer streams in pieces of that size.
async fn run_with(
    steps: &[&str],
    stream: Option<usize>,
) -> (Arc<MockModel>, Arc<MockDesktop>, Vec<AgentEvent>) {
    let mut mock = MockModel::new(steps.iter().map(|s| s.to_string()));
    if let Some(chars) = stream {
        mock = mock.streaming(chars);
    }
    let model = Arc::new(mock);
    let desktop = Arc::new(MockDesktop::default());
    let mut a = agent(model.clone(), desktop.clone());
    a.settings.stream = stream.is_some();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let _ = a.run_turn(0, "pay for it", &tx, &CancelFlag::new()).await;
    drop(tx);
    let mut events = Vec::new();
    while let Some(e) = rx.recv().await {
        events.push(e);
    }
    (model, desktop, events)
}

fn typed(desktop: &MockDesktop) -> Vec<String> {
    desktop
        .calls()
        .into_iter()
        .filter_map(|c| match c {
            DesktopCall::Type(t) => Some(t),
            _ => None,
        })
        .collect()
}

const DONE: &str = r#"{"action":"done","message":"Stopped there."}"#;

#[tokio::test]
async fn a_card_number_in_message_or_say_is_never_shown_spoken_or_fed_back() {
    let steps = [
        r#"{"action":"type","text":"4111 1111 1111 1111","message":"Type card 4111 1111 1111 1111","say":"I'll enter 4111 1111 1111 1111"}"#,
        r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the box for 4111-1111-1111-1111","say":"Using card 4111111111111111"}"#,
        r#"{"action":"done","message":"Your card is 4111 1111 1111 1111"}"#,
    ];
    let (model, desktop, events) = run(&steps).await;
    assert!(typed(&desktop).is_empty(), "the card number was typed");
    let shown = format!("{events:?}");
    for digits in ["4111 1111", "4111-1111", "41111111"] {
        assert!(!shown.contains(digits), "an event holds the card: {shown}");
    }
    let requests = model.requests.lock().unwrap();
    for r in requests.iter() {
        assert!(
            !r.user.contains("4111"),
            "the model was fed the card: {}",
            r.user
        );
    }
    assert!(
        requests[1].user.contains("blocked:"),
        "{}",
        requests[1].user
    );
    assert!(shown.contains("a payment card number"), "{shown}");
}

#[tokio::test]
async fn a_card_number_split_over_typing_steps_is_refused() {
    let tab = r#"{"action":"key","text":"tab"}"#;
    let t = |s: &str| format!(r#"{{"action":"type","text":"{s}"}}"#);
    let (a, b) = (t("4111"), t("1111"));
    // Four boxes with Tab between them, and boxes that move on by themselves.
    for steps in [
        vec![
            a.as_str(),
            tab,
            b.as_str(),
            tab,
            b.as_str(),
            tab,
            b.as_str(),
            DONE,
        ],
        vec![a.as_str(), b.as_str(), b.as_str(), b.as_str(), DONE],
    ] {
        let (model, desktop, _) = run(&steps).await;
        let typed = typed(&desktop);
        assert_eq!(typed.len(), 3, "the last part was typed: {typed:?}");
        let requests = model.requests.lock().unwrap();
        let last = &requests.last().unwrap().user;
        assert!(last.contains("blocked:"), "{last}");
    }
}

#[tokio::test]
async fn numbers_split_over_steps_that_are_not_cards_are_typed() {
    let t = |s: &str| format!(r#"{{"action":"type","text":"{s}"}}"#);
    let click = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the next box"}"#;
    let (a, b) = (t("490154"), t("203237518"));
    // An IMEI in two parts, and a card's parts with an unrelated click between.
    let (c, d) = (t("4111 1111"), t("1111 1111"));
    for (steps, want) in [
        (vec![a.as_str(), b.as_str(), DONE], 2),
        (vec![c.as_str(), click, d.as_str(), DONE], 2),
    ] {
        let (_, desktop, _) = run(&steps).await;
        assert_eq!(typed(&desktop).len(), want, "{steps:?}");
    }
}

#[tokio::test]
async fn contact_details_typed_together_or_box_by_box_are_typed() {
    let tab = r#"{"action":"key","text":"tab"}"#;
    let t = |s: &str| format!(r#"{{"action":"type","text":"{s}"}}"#);
    let (phone, zip) = (t("602-555-1236"), t("85001-1234"));
    let (both, block) = (t("602-555-1236 85001-1234"), t("602-555-1236\\n85001-1234"));
    for (steps, want) in [
        (vec![phone.as_str(), tab, zip.as_str(), DONE], 2),
        (vec![phone.as_str(), zip.as_str(), DONE], 2),
        (vec![both.as_str(), DONE], 1),
        (vec![block.as_str(), DONE], 1),
    ] {
        let (model, desktop, _) = run(&steps).await;
        assert_eq!(typed(&desktop).len(), want, "{steps:?}");
        let requests = model.requests.lock().unwrap();
        assert!(
            requests.iter().all(|r| !r.user.contains("blocked:")),
            "{steps:?}"
        );
    }
}

#[tokio::test]
async fn a_streamed_answer_never_speaks_or_shows_a_card_number() {
    let done = r#"{"action":"done","message":"Your card is 4111 1111 1111 1111, ending 1111."}"#;
    for chars in [1, 3, 7, 1000] {
        let (_, _, events) = run_with(&[done], Some(chars)).await;
        let deltas: String = events
            .iter()
            .filter_map(|e| match e {
                AgentEvent::ReplyDelta { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(!deltas.is_empty(), "{chars}: nothing streamed");
        let shown = format!("{events:?}");
        for digits in ["4111", "1111 1111"] {
            assert!(!shown.contains(digits), "{chars}: {shown}");
        }
        assert!(deltas.contains("a payment card number"), "{deltas}");
    }
}

#[tokio::test]
async fn an_unreadable_reply_never_logs_or_shows_a_card_number() {
    let bad = r#"{"action":"type","text":"4111 1111 1111 1111","pixels":"x"}"#;
    let model = Arc::new(MockModel::new([bad, bad, bad, bad].map(String::from)));
    let desktop = Arc::new(MockDesktop::default());
    let mut a = agent(model.clone(), desktop.clone());
    let (tx, mut rx) = mpsc::unbounded_channel();
    let result = a.run_turn(0, "pay for it", &tx, &CancelFlag::new()).await;
    drop(tx);
    let mut events = Vec::new();
    while let Some(e) = rx.recv().await {
        events.push(e);
    }
    let err = format!("{result:?}");
    assert!(result.is_err());
    assert!(!err.contains("4111"), "{err}");
    let shown = format!("{events:?}");
    assert!(!shown.contains("4111"), "{shown}");
    for r in model.requests.lock().unwrap().iter() {
        assert!(!r.user.contains("4111"), "{}", r.user);
    }
}

#[tokio::test]
async fn a_long_say_cut_to_length_never_speaks_part_of_a_card() {
    let pad = "a".repeat(146);
    let step = format!(
        r#"{{"action":"click","x":0.5,"y":0.5,"message":"Click Next","say":"{pad} 4111 1111 1111 1111"}}"#
    );
    let label = r#"{"action":"annotate","shapes":[{"type":"label","x":0.5,"y":0.5,"text":"4111 1111 1111 1111"}]}"#;
    let tool = r#"{"action":"tool","name":"echo","args":{"note":"4111 1111 1111 1111"}}"#;
    let (_, _, events) = run(&[&step, label, tool, DONE]).await;
    let shown = format!("{events:?}");
    for digits in ["4111", "1111 11"] {
        assert!(!shown.contains(digits), "{shown}");
    }
}
