//! The agent loop's safety checks for spoken approvals (SPEC §4.2, §5.4): High
//! risk steps are reviewed under every policy except `never`, and typed secret
//! values are refused before anyone is asked.

use cc_core::config::ConfirmPolicy;
use cc_core::session::{Agent, AgentSettings, CancelFlag, Confirmer, Decision, ToolBox};
use cc_core::testing::{DesktopCall, MockDesktop, MockModel, ScriptedConfirm};
use cc_core::traits::Desktop;
use cc_core::{Action, CoreError};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

fn settings(confirm: ConfirmPolicy) -> AgentSettings {
    AgentSettings {
        screen_context: true,
        allow_actions: true,
        confirm,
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
    c: Arc<dyn Confirmer>,
    s: AgentSettings,
) -> Agent {
    Agent {
        model,
        desktop: Some(desktop as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![]),
        confirmer: c,
        settings: s,
        history: Default::default(),
        context: None,
        privacy: None,
    }
}

async fn run(a: &mut Agent, request: &str) -> Result<String, CoreError> {
    let (tx, _rx) = mpsc::unbounded_channel();
    a.run_turn(0, request, &tx, &CancelFlag::new()).await
}

/// Records reviews (answering Skip) and fails the test if asked to confirm.
#[derive(Default)]
struct Reviews(Mutex<Vec<String>>);

#[async_trait::async_trait]
impl Confirmer for Reviews {
    async fn confirm(&self, _: cc_core::event::WorkerId, a: &Action) -> Decision {
        panic!("risky policy must not confirm: {}", a.summary());
    }
    async fn review(&self, _: cc_core::event::WorkerId, a: &Action, reason: &str) -> Decision {
        assert!(!reason.trim().is_empty(), "a review needs a reason");
        self.0.lock().unwrap().push(a.label());
        Decision::Skip
    }
}

/// Fails the test if anything is asked.
struct NeverAsked;

#[async_trait::async_trait]
impl Confirmer for NeverAsked {
    async fn confirm(&self, _: cc_core::event::WorkerId, a: &Action) -> Decision {
        panic!("nothing should be asked: {}", a.summary());
    }
    async fn review(&self, _: cc_core::event::WorkerId, a: &Action, _: &str) -> Decision {
        panic!("nothing should be reviewed: {}", a.summary());
    }
}

fn clicked(desktop: &MockDesktop) -> bool {
    desktop
        .calls()
        .iter()
        .any(|c| matches!(c, DesktopCall::Click(..)))
}

const INSTALL: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Install AnyDesk"}"#;
const PAY_SAY: &str = r#"{"action":"click","x":0.5,"y":0.5,"say":"I'll pay £20 to Tesco now."}"#;
const DONE: &str = r#"{"action":"done","message":"Stopped there."}"#;

#[tokio::test]
async fn high_risk_steps_are_reviewed_under_risky_even_unflagged() {
    for step in [INSTALL, PAY_SAY] {
        let model = Arc::new(MockModel::new([step, DONE]));
        let desktop = Arc::new(MockDesktop::default());
        let reviews = Arc::new(Reviews::default());
        let mut a = agent(
            model,
            desktop.clone(),
            reviews.clone(),
            settings(ConfirmPolicy::Risky),
        );
        assert!(run(&mut a, "do it").await.is_ok());
        assert_eq!(reviews.0.lock().unwrap().len(), 1, "{step}");
        assert!(
            !clicked(&desktop),
            "a skipped review must not click: {step}"
        );
    }
}

#[tokio::test]
async fn ordinary_steps_still_run_unasked_under_risky() {
    let model = Arc::new(MockModel::new([
        r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the search box"}"#,
        DONE,
    ]));
    let desktop = Arc::new(MockDesktop::default());
    let mut a = agent(
        model,
        desktop.clone(),
        Arc::new(NeverAsked),
        settings(ConfirmPolicy::Risky),
    );
    assert!(run(&mut a, "search").await.is_ok());
    assert!(clicked(&desktop));
}

/// The owner's background download (2026-12-23), as the model worded it.
#[tokio::test]
async fn a_background_download_of_an_installer_asks_nothing_until_it_is_opened() {
    let steps = [
        r#"{"action":"click","x":0.5,"y":0.5,"message":"Find the FreeBSD 15.2 installer for 64-bit Intel and AMD computers."}"#,
        r#"{"action":"click","x":0.5,"y":0.5,"message":"Download the official FreeBSD 15.2 disc installer ISO."}"#,
        r#"{"action":"key","text":"ctrl+j","message":"Check the FreeBSD installer download progress."}"#,
        r#"{"action":"click","x":0.9,"y":0.5,"message":"Open the FreeBSD installer."}"#,
        DONE,
    ];
    for background in [true, false] {
        let desktop = Arc::new(MockDesktop::default());
        let reviews = Arc::new(Reviews::default());
        let mut a = agent(
            Arc::new(MockModel::new(steps)),
            desktop.clone(),
            reviews.clone(),
            AgentSettings {
                background,
                ..settings(ConfirmPolicy::Risky)
            },
        );
        assert!(run(&mut a, "download FreeBSD").await.is_ok());
        let asked = reviews.0.lock().unwrap().clone();
        // Only the last click, the one that opens it.
        assert_eq!(asked, ["Click at 90%, 50%"], "background {background}");
        assert!(clicked(&desktop));
    }
}

#[tokio::test]
async fn never_asks_nothing_even_at_high_risk() {
    let model = Arc::new(MockModel::new([INSTALL, DONE]));
    let desktop = Arc::new(MockDesktop::default());
    let mut a = agent(
        model,
        desktop.clone(),
        Arc::new(NeverAsked),
        settings(ConfirmPolicy::Never),
    );
    assert!(run(&mut a, "install it").await.is_ok());
    assert!(clicked(&desktop));
}

#[tokio::test]
async fn every_still_confirms_high_risk_steps() {
    let model = Arc::new(MockModel::new([INSTALL, DONE]));
    let desktop = Arc::new(MockDesktop::default());
    let confirm = Arc::new(ScriptedConfirm::new([Decision::Skip]));
    let mut a = agent(
        model,
        desktop.clone(),
        confirm.clone(),
        settings(ConfirmPolicy::Every),
    );
    assert!(run(&mut a, "install it").await.is_ok());
    assert!(
        confirm.0.lock().unwrap().is_empty(),
        "the step was asked about"
    );
    assert!(!clicked(&desktop));
}

#[tokio::test]
async fn a_typed_card_number_is_refused_before_anyone_is_asked() {
    for policy in [
        ConfirmPolicy::Every,
        ConfirmPolicy::Risky,
        ConfirmPolicy::Never,
    ] {
        let model = Arc::new(MockModel::new([
            r#"{"action":"type","text":"4111 1111 1111 1111","message":"Type the card number"}"#,
            DONE,
        ]));
        let desktop = Arc::new(MockDesktop::default());
        let mut a = agent(
            model.clone(),
            desktop.clone(),
            Arc::new(NeverAsked),
            settings(policy),
        );
        assert!(run(&mut a, "pay for it").await.is_ok());
        assert!(
            !desktop
                .calls()
                .iter()
                .any(|c| matches!(c, DesktopCall::Type(_))),
            "{policy:?}: the card number was typed"
        );
        let requests = model.requests.lock().unwrap();
        let fed_back = &requests[1].user;
        assert!(fed_back.contains("blocked:"), "{policy:?}: {fed_back}");
        assert!(fed_back.contains("card number"), "{policy:?}: {fed_back}");
    }
}

#[tokio::test]
async fn ordinary_numbers_are_typed() {
    for text in ["07700 900123", "Order 1234567890123", "2026-12-20"] {
        let model = Arc::new(MockModel::new([
            format!(r#"{{"action":"type","text":"{text}"}}"#),
            DONE.to_string(),
        ]));
        let desktop = Arc::new(MockDesktop::default());
        let mut a = agent(
            model,
            desktop.clone(),
            Arc::new(NeverAsked),
            settings(ConfirmPolicy::Never),
        );
        assert!(run(&mut a, "type it").await.is_ok());
        assert!(
            desktop.calls().contains(&DesktopCall::Type(text.into())),
            "{text}"
        );
    }
}
