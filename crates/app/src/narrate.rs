//! Spoken progress for work the user cannot see on screen: a web search, a file
//! search, a draft being written, a task starting on the hidden back desk. Steps
//! that show up on screen (clicks, typing, opening apps) stay quiet.

use cc_core::action::ActionKind;
use cc_core::event::{AgentEvent, WorkerId};
use cc_core::workers::is_background;
use std::collections::HashSet;

/// Longest search query read out, in words.
const QUERY_WORDS: usize = 10;

/// Remembers what was already said in each turn, so a turn that searches five
/// times speaks once.
#[derive(Default)]
pub struct Narrator {
    said: HashSet<(WorkerId, String)>,
}

impl Narrator {
    /// The line to speak for `event`, if any.
    pub fn line(&mut self, event: &AgentEvent) -> Option<String> {
        match event {
            AgentEvent::Started { worker, .. } => {
                self.forget(*worker);
                is_background(*worker)
                    .then(|| "Okay, I'm working on that in the background.".to_string())
            }
            AgentEvent::Finished { worker } => {
                self.forget(*worker);
                None
            }
            // The back desk is never on screen, but a running commentary while the
            // user works would be noise: they hear the start and the hand-off.
            AgentEvent::Planned { worker, .. } if is_background(*worker) => None,
            AgentEvent::Planned { worker, action } if action.action == ActionKind::Tool => {
                let name = action.name.as_deref().unwrap_or_default();
                let line = tool_line(name, action.args.as_ref())?;
                self.said
                    .insert((*worker, name.to_string()))
                    .then_some(line)
            }
            _ => None,
        }
    }

    fn forget(&mut self, worker: WorkerId) {
        self.said.retain(|(w, _)| *w != worker);
    }
}

/// What to say while `tool` runs. `None` for tools whose result appears on screen
/// at once, or that finish too fast to need it.
fn tool_line(tool: &str, args: Option<&serde_json::Value>) -> Option<String> {
    Some(match tool {
        "calculator" | "open" | "open_app" | "hand_off" => return None,
        "web_search" => match args.and_then(|a| a["query"].as_str()).map(short) {
            Some(q) if !q.is_empty() => format!("Searching the web for {q}."),
            _ => "Searching the web.".into(),
        },
        "find_files" => "Looking through your files.".into(),
        "draft_email" => "Writing the draft.".into(),
        "chart" => "Making the chart.".into(),
        "diagram" => "Drawing the diagram.".into(),
        _ => "Working on it.".into(),
    })
}

fn short(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out = words[..words.len().min(QUERY_WORDS)].join(" ");
    if words.len() > QUERY_WORDS {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::action::Action;
    use cc_core::workers::BACKGROUND_BASE;
    use serde_json::json;

    fn tool(worker: WorkerId, name: &str, args: serde_json::Value) -> AgentEvent {
        AgentEvent::Planned {
            worker,
            action: Action {
                action: ActionKind::Tool,
                name: Some(name.into()),
                args: Some(args),
                ..Action::default()
            },
        }
    }

    #[test]
    fn web_search_says_what_it_looks_up() {
        let mut n = Narrator::default();
        let line = n.line(&tool(0, "web_search", json!({"query": "linux news today"})));
        assert_eq!(
            line.as_deref(),
            Some("Searching the web for linux news today.")
        );
    }

    #[test]
    fn long_queries_are_cut_short() {
        let q = "one two three four five six seven eight nine ten eleven twelve";
        let line = Narrator::default()
            .line(&tool(0, "web_search", json!({ "query": q })))
            .unwrap();
        assert!(
            line.ends_with("ten….") && !line.contains("eleven"),
            "{line}"
        );
    }

    #[test]
    fn invisible_tools_are_narrated_visible_ones_are_not() {
        let mut n = Narrator::default();
        assert!(n.line(&tool(0, "find_files", json!({}))).is_some());
        assert!(n.line(&tool(0, "draft_email", json!({}))).is_some());
        assert!(n.line(&tool(0, "some_new_tool", json!({}))).is_some());
        assert!(
            n.line(&tool(0, "open_app", json!({"name": "files"})))
                .is_none()
        );
        assert!(n.line(&tool(0, "calculator", json!({}))).is_none());
        let click = AgentEvent::Planned {
            worker: 0,
            action: Action {
                action: ActionKind::Click,
                ..Action::default()
            },
        };
        assert!(n.line(&click).is_none());
    }

    #[test]
    fn each_tool_speaks_once_per_turn() {
        let mut n = Narrator::default();
        let search = tool(0, "web_search", json!({"query": "a"}));
        assert!(n.line(&search).is_some());
        assert!(n.line(&search).is_none());
        // Another worker is a separate conversation.
        assert!(
            n.line(&tool(1, "web_search", json!({"query": "a"})))
                .is_some()
        );
        n.line(&AgentEvent::Finished { worker: 0 });
        assert!(n.line(&search).is_some());
    }

    #[test]
    fn background_tasks_announce_the_start_only() {
        let mut n = Narrator::default();
        let worker = BACKGROUND_BASE + 1;
        let start = AgentEvent::Started {
            worker,
            prompt: "find x".into(),
        };
        assert!(n.line(&start).unwrap().contains("background"));
        assert!(
            n.line(&tool(worker, "web_search", json!({"query": "x"})))
                .is_none()
        );
        let foreground = AgentEvent::Started {
            worker: 0,
            prompt: "hi".into(),
        };
        assert!(n.line(&foreground).is_none());
    }
}
