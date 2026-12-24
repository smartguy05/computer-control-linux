//! The real agent loop (`cc_core::session::Agent`) with a `MockModel`, a
//! `MockDesktop` and a `VoiceConfirmer` over a `UiConfirmer`, answered by a
//! `ScriptedHearing`: spoken approvals without audio devices.

use cc_assistant::UiEvent;
use cc_assistant::approve::{Floor, Rules, ScriptedHearing, VoiceConfirmer};
use cc_assistant::confirm::UiConfirmer;
use cc_core::config::{ApproveBy, ConfirmPolicy};
use cc_core::session::{Agent, AgentSettings, CancelFlag, Confirmer, ToolBox};
use cc_core::testing::{DesktopCall, MockDesktop, MockModel};
use cc_core::traits::Desktop;
use cc_core::{Action, CoreError};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::mpsc;

/// An ordinary click (normal risk).
pub const CLICK: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click the Send button"}"#;
/// A second ordinary click.
pub const CLICK2: &str = r#"{"action":"click","x":0.6,"y":0.6,"message":"Click the Next button"}"#;
/// A purchase (high risk, reviewed under `risky`).
pub const BUY: &str =
    r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Buy now to buy the kettle for £25"}"#;
pub const DONE: &str = r#"{"action":"done","message":"Done."}"#;

pub fn action(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

/// A voice confirmer and everything around it.
pub struct Voiced {
    pub confirmer: Arc<VoiceConfirmer>,
    pub cards: Arc<UiConfirmer>,
    pub hearing: Arc<ScriptedHearing>,
    pub ui: async_channel::Receiver<UiEvent>,
    /// How many times the stop hook ran.
    pub stops: Arc<AtomicUsize>,
    /// The confirmer's floor (the hearing records whether it was open).
    pub floor: Floor,
}

/// A `VoiceConfirmer` approving by `by` with `retries` retries, answered by
/// `hearing` (which records whether the floor was open as it listened); its
/// stop hook is counted.
pub fn voiced(by: ApproveBy, hearing: ScriptedHearing, retries: u32) -> Voiced {
    let (tx, ui) = async_channel::unbounded();
    let cards = Arc::new(UiConfirmer::new(tx.clone(), 5));
    let floor = Floor::new();
    let hearing = Arc::new(hearing.watching(floor.clone()));
    let rules = Rules {
        window: Duration::from_millis(15_000),
        retries,
        wake: None,
    };
    let confirmer = Arc::new(VoiceConfirmer::new(
        cards.clone(),
        tx,
        hearing.clone(),
        by,
        rules,
        floor.clone(),
    ));
    let stops = Arc::new(AtomicUsize::new(0));
    let counted = stops.clone();
    confirmer.on_stop(Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    Voiced {
        confirmer,
        cards,
        hearing,
        ui,
        stops,
        floor,
    }
}

impl Voiced {
    pub fn stops(&self) -> usize {
        self.stops.load(Ordering::SeqCst)
    }

    /// Every UI event sent so far.
    pub fn events(&self) -> Vec<UiEvent> {
        let mut out = Vec::new();
        while let Ok(e) = self.ui.try_recv() {
            out.push(e);
        }
        out
    }
}

pub fn settings(confirm: ConfirmPolicy) -> AgentSettings {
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

/// An agent on `replies` that asks `confirmer` as `confirm` says.
pub fn agent(
    replies: &[&'static str],
    confirmer: Arc<dyn Confirmer>,
    confirm: ConfirmPolicy,
) -> (Agent, Arc<MockModel>, Arc<MockDesktop>) {
    let model = Arc::new(MockModel::new(replies.iter().copied()));
    let desktop = Arc::new(MockDesktop::default());
    let a = Agent {
        model: model.clone(),
        desktop: Some(desktop.clone() as Arc<dyn Desktop>),
        tools: ToolBox::new(vec![]),
        confirmer,
        settings: settings(confirm),
        history: Default::default(),
        context: None,
        privacy: None,
    };
    (a, model, desktop)
}

/// One turn of `a`, failing the test if it takes longer than 10 s.
pub async fn turn(a: &mut Agent, request: &str) -> Result<String, CoreError> {
    let (tx, _rx) = mpsc::unbounded_channel();
    tokio::time::timeout(
        Duration::from_secs(10),
        a.run_turn(0, request, &tx, &CancelFlag::new()),
    )
    .await
    .expect("the turn ends")
}

pub fn clicks(desktop: &MockDesktop) -> usize {
    desktop
        .calls()
        .iter()
        .filter(|c| matches!(c, DesktopCall::Click(..)))
        .count()
}

/// Wait (up to 10 s) until `ok` holds.
pub async fn eventually(what: &str, ok: impl Fn() -> bool) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while !ok() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{what} did not happen"));
}
