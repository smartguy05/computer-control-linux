//! Puts a turn back together from the agent's events.

use cc_core::AgentEvent;
use cc_core::action::{Action, ActionKind};
use cc_core::event::WorkerId;
use cc_core::workers::{is_background, is_model_worded, is_scheduled};
use std::collections::HashMap;

/// One finished turn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turned {
    pub request: String,
    /// Files, apps and sites the assistant opened.
    pub opened: Vec<String>,
    /// What it did, without any text it typed.
    pub steps: Vec<String>,
    /// It ended with an answer, not an error.
    pub ok: bool,
    /// It ran on the user's own screen.
    pub foreground: bool,
    /// The request is not all his words (the model wrote a task it handed to
    /// the background, or one came back from there with our question in it), so nothing is learnt from it or reported as said.
    pub model_worded: bool,
}

#[derive(Default)]
pub struct TurnLog {
    open: HashMap<WorkerId, Turned>,
}

/// The step in words. What was typed stays out: it may be private.
fn describe(a: &Action) -> Option<String> {
    let message = a.message.as_deref().unwrap_or("").trim();
    Some(
        match a.action {
            ActionKind::Tool => {
                let name = a.name.as_deref().unwrap_or("?");
                match opened(a) {
                    Some(target) => format!("{name} {target}"),
                    None => name.to_string(),
                }
            }
            ActionKind::Key => format!("press {} {message}", a.text.as_deref().unwrap_or("")),
            ActionKind::Type => "type the text".into(),
            ActionKind::Click => format!("click {message}"),
            ActionKind::Scroll => format!("scroll {message}"),
            _ => return None,
        }
        .trim()
        .to_string(),
    )
}

fn opened(a: &Action) -> Option<String> {
    let args = a.args.as_ref()?;
    let target = match a.name.as_deref()? {
        "open" => args["target"].as_str()?,
        "open_app" => args["name"].as_str()?,
        _ => return None,
    };
    // Only the host of a web address: the rest can carry tokens, or words from a page
    // that must not reach the learner.
    Some(if target.contains("://") {
        target.split('/').take(3).collect::<Vec<_>>().join("/")
    } else {
        target.to_string()
    })
}

impl TurnLog {
    /// Follow the events; returns a turn when it finishes. Scheduled tasks are left
    /// out: nobody said anything just now.
    pub fn on_event(&mut self, e: &AgentEvent) -> Option<Turned> {
        let worker = e.worker();
        if is_scheduled(worker) {
            return None;
        }
        match e {
            AgentEvent::Started { prompt, .. } => {
                self.open.insert(
                    worker,
                    Turned {
                        request: prompt.clone(),
                        foreground: !is_background(worker),
                        model_worded: is_model_worded(worker),
                        ..Turned::default()
                    },
                );
            }
            // A task brought to his screen: its text may quote our question.
            AgentEvent::Carried { .. } => self.open.get_mut(&worker)?.model_worded = true,
            AgentEvent::Planned { action, .. } => {
                let turn = self.open.get_mut(&worker)?;
                turn.steps.extend(describe(action));
                if turn.foreground && action.action == ActionKind::Tool {
                    turn.opened.extend(opened(action));
                }
            }
            AgentEvent::Reply { .. } => self.open.get_mut(&worker)?.ok = true,
            AgentEvent::Finished { .. } => return self.open.remove(&worker),
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::workers::{HANDED_BASE, HANDED_EXTRA_BASE, SCHEDULED_BASE};

    fn planned(worker: WorkerId, json: &str) -> AgentEvent {
        AgentEvent::Planned {
            worker,
            action: serde_json::from_str(json).unwrap(),
            at: None,
            plan: cc_core::StepPlan::Runs,
        }
    }

    #[test]
    fn collects_steps_without_typed_text() {
        let mut log = TurnLog::default();
        let started = |worker| AgentEvent::Started {
            worker,
            prompt: "add milk to my list".into(),
        };
        assert_eq!(log.on_event(&started(0)), None);
        for step in [
            r#"{"action":"tool","name":"open","args":{"target":"https://a.example/x?key=1"}}"#,
            r#"{"action":"click","x":0.1,"y":0.1,"message":"Click the list"}"#,
            r#"{"action":"type","text":"secret milk","message":"Type secret milk"}"#,
            r#"{"action":"key","text":"ctrl+s"}"#,
            r#"{"action":"done","message":"Added."}"#,
        ] {
            log.on_event(&planned(0, step));
        }
        log.on_event(&AgentEvent::Reply {
            worker: 0,
            text: "Added.".into(),
        });
        let t = log.on_event(&AgentEvent::Finished { worker: 0 }).unwrap();
        assert_eq!(
            t.steps,
            [
                "open https://a.example",
                "click Click the list",
                "type the text",
                "press ctrl+s"
            ]
        );
        assert_eq!(t.opened, ["https://a.example"]);
        assert!(t.ok && t.foreground);
        assert!(!t.model_worded);
        // A task the model handed over is followed, but not as his words.
        for worker in [HANDED_BASE, HANDED_EXTRA_BASE] {
            log.on_event(&started(worker));
            let t = log.on_event(&AgentEvent::Finished { worker }).unwrap();
            assert!(t.model_worded);
        }
        // Nor is a task brought back to his screen.
        log.on_event(&started(0));
        log.on_event(&AgentEvent::Carried { worker: 0 });
        let t = log.on_event(&AgentEvent::Finished { worker: 0 }).unwrap();
        assert!(t.model_worded && t.foreground);
        // Scheduled tasks are not the user talking.
        log.on_event(&started(SCHEDULED_BASE));
        let end = AgentEvent::Finished {
            worker: SCHEDULED_BASE,
        };
        assert_eq!(log.on_event(&end), None);
    }
}
