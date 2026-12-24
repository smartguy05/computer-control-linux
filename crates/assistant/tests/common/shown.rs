//! UI events for the overlay tests.

use cc_assistant::UiEvent;
use cc_core::action::Point;
use cc_core::action::about::about;
use cc_core::{Action, AgentEvent, StepPlan};

pub fn click(message: &str) -> Action {
    let json = format!(r#"{{"action":"click","x":0.25,"y":0.5,"message":"{message}"}}"#);
    serde_json::from_str(&json).unwrap()
}

pub fn confirm(id: u64, worker: usize) -> UiEvent {
    let action = click("Send it");
    UiEvent::Confirm {
        id,
        worker,
        about: about(&action, None, None),
        action,
    }
}

pub fn review(id: u64, worker: usize) -> UiEvent {
    let action = click("Send it");
    UiEvent::Review {
        id,
        worker,
        reason: "Sends a message".into(),
        seconds: 5,
        about: about(&action, None, None),
        action,
    }
}

pub fn started(worker: usize) -> UiEvent {
    UiEvent::Agent(AgentEvent::Started {
        worker,
        prompt: "x".into(),
    })
}

pub fn finished(worker: usize) -> UiEvent {
    UiEvent::Agent(AgentEvent::Finished { worker })
}

/// What a working turn shows: its status, a step with the pointer, words as
/// they are written, a mark, an answer.
pub fn at_work(worker: usize) -> Vec<UiEvent> {
    [
        AgentEvent::Status {
            worker,
            text: "Thinking…".into(),
        },
        AgentEvent::Planned {
            worker,
            action: click("Click Send"),
            at: Some(Point { x: 0.2, y: 0.5 }),
            plan: StepPlan::Runs,
        },
        AgentEvent::ReplyDelta {
            worker,
            text: "It is".into(),
        },
        AgentEvent::Highlight {
            worker,
            rect: cc_core::action::Rect {
                x: 0.1,
                y: 0.1,
                width: 0.2,
                height: 0.1,
            },
            message: "Here".into(),
        },
        AgentEvent::Reply {
            worker,
            text: "It is sunny.".into(),
        },
    ]
    .map(UiEvent::Agent)
    .into()
}
