//! `overlay::forward` drives an [`OverlaySink`] through the bridge's mapping;
//! here the sink is a recording mock instead of the GNOME extension.

use async_trait::async_trait;
use cc_assistant::overlay::forward;
use cc_assistant::{OverlayCaps, OverlaySink, UiEvent, VoiceState};
use cc_core::{Action, AgentEvent, CoreError};
use std::sync::{Arc, Mutex};

/// Records every call as text; `fail` makes every call return an error.
#[derive(Default)]
struct Recorder {
    calls: Mutex<Vec<String>>,
    fail: bool,
}

impl Recorder {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    fn log(&self, call: String) -> cc_core::Result<()> {
        self.calls.lock().unwrap().push(call);
        if self.fail {
            Err(CoreError::Desktop("overlay went away".into()))
        } else {
            Ok(())
        }
    }
}

#[async_trait]
impl OverlaySink for Recorder {
    async fn set_state(&self, state: &str) -> cc_core::Result<()> {
        self.log(format!("state {state}"))
    }
    async fn caption(&self, role: &str, text: &str) -> cc_core::Result<()> {
        self.log(format!("caption {role}: {text}"))
    }
    async fn highlight(
        &self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        label: &str,
    ) -> cc_core::Result<()> {
        self.log(format!("highlight {x} {y} {width} {height} {label}"))
    }
    async fn pointer(&self, x: f64, y: f64) -> cc_core::Result<()> {
        self.log(format!("pointer {x} {y}"))
    }
    async fn clear_annotations(&self) -> cc_core::Result<()> {
        self.log("clear".into())
    }
    async fn review(
        &self,
        id: u64,
        title: &str,
        detail: &str,
        seconds: u32,
    ) -> cc_core::Result<()> {
        self.log(format!("review {id} {title} / {detail} {seconds}s"))
    }
    async fn ask(&self, id: u64, title: &str, detail: &str) -> cc_core::Result<()> {
        self.log(format!("ask {id} {title} / {detail}"))
    }
    async fn dismiss(&self, id: u64) -> cc_core::Result<()> {
        self.log(format!("dismiss {id}"))
    }
    async fn show_entry(&self) -> cc_core::Result<()> {
        self.log("entry".into())
    }
    async fn card(
        &self,
        id: u64,
        title: &str,
        detail: &str,
        buttons: &[String],
    ) -> cc_core::Result<()> {
        self.log(format!(
            "card {id} {title} / {detail} [{}]",
            buttons.join(",")
        ))
    }
    async fn set_background(&self, count: u32) -> cc_core::Result<()> {
        self.log(format!("background {count}"))
    }
    async fn annotate(&self, shapes_json: &str) -> cc_core::Result<()> {
        self.log(format!("annotate {shapes_json}"))
    }
    async fn show_image(&self, id: u64, path: &str, title: &str) -> cc_core::Result<()> {
        self.log(format!("image {id} {path} {title}"))
    }
    async fn set_privacy(&self, apps_json: &str) -> cc_core::Result<()> {
        self.log(format!("privacy {apps_json}"))
    }
}

fn click(message: &str) -> Action {
    serde_json::from_str(&format!(
        r#"{{"action":"click","x":0.25,"y":0.5,"message":"{message}"}}"#
    ))
    .unwrap()
}

/// Run `events` through `forward`; what the sink got and what the panel got.
async fn run(sink: Option<Arc<Recorder>>, caps: OverlayCaps, events: Vec<UiEvent>) -> Vec<UiEvent> {
    let (tx, rx) = async_channel::unbounded();
    let (panel_tx, panel_rx) = async_channel::unbounded();
    for e in events {
        tx.send(e).await.unwrap();
    }
    drop(tx);
    let sink = sink.map(|s| s as Arc<dyn OverlaySink>);
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        forward(sink, caps, rx, panel_tx),
    )
    .await
    .expect("forward returns once the events end");
    assert!(
        panel_rx.is_closed(),
        "the panel channel is closed at the end"
    );
    let mut panel = Vec::new();
    while let Ok(e) = panel_rx.try_recv() {
        panel.push(e);
    }
    panel
}

#[tokio::test]
async fn an_agent_turn_drives_the_pill_pointer_and_captions() {
    let sink = Arc::new(Recorder::default());
    let events = vec![
        UiEvent::Agent(AgentEvent::Started {
            worker: 0,
            prompt: "x".into(),
        }),
        UiEvent::Agent(AgentEvent::Planned {
            worker: 0,
            action: click("Click Save"),
            at: Some(cc_core::action::Point { x: 0.625, y: 0.5 }),
            plan: cc_core::StepPlan::Runs,
        }),
        UiEvent::Voice(VoiceState::Armed),
        UiEvent::Agent(AgentEvent::Finished { worker: 0 }),
    ];
    let panel = run(Some(sink.clone()), OverlayCaps::default(), events).await;
    assert_eq!(
        sink.calls(),
        [
            "clear",
            "state thinking",
            "state acting",
            "pointer 0.625 0.5",
            "caption status: Click Save",
            "state thinking",
            "state armed",
            "dismiss 0",
        ]
    );
    assert_eq!(panel.len(), 4, "the panel keeps the history");
}

#[tokio::test]
async fn confirmations_go_to_the_overlay_not_the_panel() {
    let sink = Arc::new(Recorder::default());
    let events = vec![
        UiEvent::Review {
            id: 7,
            worker: 0,
            action: click("Send"),
            reason: "Send the email".into(),
            seconds: 3,
            about: cc_core::action::about::about(&click("Send"), None, None),
        },
        UiEvent::Confirm {
            id: 8,
            worker: 0,
            action: click("Delete"),
            about: cc_core::action::about::about(&click("Delete"), None, None),
        },
        UiEvent::Notice("hi".into()),
    ];
    let panel = run(Some(sink.clone()), OverlayCaps::default(), events).await;
    assert_eq!(
        sink.calls(),
        [
            "review 7 Send / Send the email 3s",
            // What it is for, in words: never coordinates.
            "ask 8 Delete / ",
            "caption notice: hi",
        ]
    );
    assert!(matches!(panel.as_slice(), [UiEvent::Notice(t)] if t == "hi"));
}

#[tokio::test]
async fn capabilities_choose_cards_or_captions() {
    let hand_off = || UiEvent::HandOff {
        id: 1 << 40,
        title: "Done: Flights".into(),
        summary: "Cheapest is $212.".into(),
        buttons: vec!["show=Show me".into(), "dismiss=Dismiss".into()],
    };
    let privacy = || UiEvent::Privacy("[]".into());

    let old = Arc::new(Recorder::default());
    run(
        Some(old.clone()),
        OverlayCaps::default(),
        vec![hand_off(), privacy()],
    )
    .await;
    assert_eq!(
        old.calls(),
        ["caption assistant: Done: Flights: Cheapest is $212."]
    );

    let new = Arc::new(Recorder::default());
    let caps = OverlayCaps {
        cards: true,
        marks: true,
        privacy: true,
    };
    run(Some(new.clone()), caps, vec![hand_off(), privacy()]).await;
    assert_eq!(
        new.calls(),
        [
            format!(
                "card {} Done: Flights / Cheapest is $212. [show=Show me,dismiss=Dismiss]",
                1u64 << 40
            ),
            "privacy []".to_string(),
        ]
    );
}

#[tokio::test]
async fn without_an_overlay_everything_goes_to_the_panel() {
    let events = vec![
        UiEvent::Confirm {
            id: 1,
            worker: 0,
            action: click("Delete"),
            about: cc_core::action::about::about(&click("Delete"), None, None),
        },
        UiEvent::Privacy("[]".into()),
        UiEvent::Toggle,
    ];
    let panel = run(None, OverlayCaps::default(), events).await;
    assert_eq!(panel.len(), 3);
}

#[tokio::test]
async fn a_failing_overlay_does_not_stop_the_forwarding() {
    let sink = Arc::new(Recorder {
        fail: true,
        ..Recorder::default()
    });
    let events = vec![UiEvent::Notice("one".into()), UiEvent::Notice("two".into())];
    let panel = run(Some(sink.clone()), OverlayCaps::default(), events).await;
    assert_eq!(sink.calls(), ["caption notice: one", "caption notice: two"]);
    assert_eq!(panel.len(), 2);
}
