//! Spoken progress for work the user cannot see, and the start and end of longer
//! tasks.
//!
//! - A step's `say` line is spoken. The model writes it for lookups ("Checking
//!   tomorrow's weather.") and as a one-line summary at the start of a multi-step
//!   task. Only the first `say` on an input step is used, so a chatty model cannot
//!   narrate every click.
//! - An unseen tool step without `say` gets a generic line ("Searching the web
//!   for …"), once per tool per turn.
//! - A turn that announced itself and then acted ends with "All done." when the
//!   model's own wrap-up is missing; an empty answer to a turn that did nothing
//!   asks the user to say it another way.
//! - Background tasks announce their start and any failure; the hand-off speaks
//!   the end. Their steps stay quiet.
//!
//! Single visible steps (open a tab, move a window) stay silent.

pub mod failure;

use cc_core::CoreError;
use cc_core::action::{Action, ActionKind};
use cc_core::event::{AgentEvent, WorkerId};
use cc_core::workers::{is_background, is_scheduled};
use std::collections::{HashMap, HashSet};

/// Longest search query read out, in words.
const QUERY_WORDS: usize = 10;
/// Longest error read out, in words.
const ERROR_WORDS: usize = 12;

/// What one turn has said and done so far.
#[derive(Default)]
struct TurnState {
    tools: HashSet<String>,
    said: bool,
    acted: bool,
}

/// Remembers each worker's turn, so lines are not repeated.
#[derive(Default)]
pub struct Narrator {
    turns: HashMap<WorkerId, TurnState>,
}

impl Narrator {
    /// The line to speak for `event`, if any.
    pub fn line(&mut self, event: &AgentEvent) -> Option<String> {
        let worker = event.worker();
        match event {
            AgentEvent::Started { .. } => {
                self.turns.insert(worker, TurnState::default());
                // A scheduled task starts by itself: only its result is news.
                (is_background(worker) && !is_scheduled(worker))
                    .then(|| "Okay, I'm working on that in the background.".to_string())
            }
            AgentEvent::Finished { .. } => {
                self.turns.remove(&worker);
                None
            }
            AgentEvent::Error { message, .. } if is_background(worker) => {
                (*message != CoreError::Cancelled.to_string()).then(|| {
                    format!(
                        "Your background task couldn't finish: {}",
                        sentence(message)
                    )
                })
            }
            // The back desk is never on screen, but a running commentary while the
            // user works would be noise. Approvals are asked aloud elsewhere.
            _ if is_background(worker) => None,
            AgentEvent::Planned { action, .. } => self.planned(worker, action),
            AgentEvent::Reply { text, .. } => {
                let t = self.turns.get(&worker)?;
                if !text.trim().is_empty() {
                    return None;
                }
                match (t.said, t.acted) {
                    (true, true) => Some("All done.".to_string()),
                    // Nothing done, nothing said: an empty answer must not be silence.
                    (false, false) => Some(
                        "Sorry, I'm not sure what to do with that. Could you say it another way?"
                            .to_string(),
                    ),
                    // A single visible step speaks for itself; a lookup was said.
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn planned(&mut self, worker: WorkerId, action: &Action) -> Option<String> {
        let t = self.turns.entry(worker).or_default();
        if action.action == ActionKind::Tool {
            let name = action.name.clone().unwrap_or_default();
            let line = match &action.say {
                Some(say) => Some(say.clone()),
                None => tool_line(&name, action.args.as_ref()),
            }?;
            if !t.tools.insert(name) {
                return None;
            }
            t.said = true;
            return Some(line);
        }
        if action.action.is_terminal() {
            return None;
        }
        t.acted = true;
        match &action.say {
            Some(say) if !t.said => {
                t.said = true;
                Some(say.clone())
            }
            _ => None,
        }
    }
}

/// The fallback line while `tool` runs. `None` for tools whose result appears on
/// screen at once, or that finish too fast to need it.
fn tool_line(tool: &str, args: Option<&serde_json::Value>) -> Option<String> {
    Some(match tool {
        "calculator" | "open" | "open_app" | "hand_off" | "recall" | "schedule" => return None,
        "web_search" => match args
            .and_then(|a| a["query"].as_str())
            .map(|q| words(q, QUERY_WORDS))
        {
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

/// What was just scheduled, with its time in words. Always said aloud, by the app
/// and not the model, so a misheard time is noticed.
pub fn scheduled(event: &AgentEvent) -> Option<String> {
    match event {
        AgentEvent::ToolOutput { name, message, .. }
            if name == "schedule" && message.starts_with("I'll ") =>
        {
            Some(message.clone())
        }
        _ => None,
    }
}

/// The first sentence of an error, short enough to say.
fn sentence(message: &str) -> String {
    let first = message.split(['.', '\n']).next().unwrap_or(message).trim();
    let mut out = words(first, ERROR_WORDS);
    if !out.ends_with('…') {
        out.push('.');
    }
    out
}

fn words(text: &str, max: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out = words[..words.len().min(max)].join(" ");
    if words.len() > max {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::workers::BACKGROUND_BASE;
    use serde_json::json;

    #[test]
    fn scheduling_is_confirmed_and_scheduled_tasks_start_quietly() {
        let out = |message: &str| AgentEvent::ToolOutput {
            worker: 0,
            name: "schedule".into(),
            message: message.into(),
            files: vec![],
        };
        assert!(scheduled(&out("I'll remind you today at 3 PM: call")).is_some());
        assert!(scheduled(&out("Nothing is scheduled.")).is_none());
        let started = |worker| AgentEvent::Started {
            worker,
            prompt: "x".into(),
        };
        let mut n = Narrator::default();
        assert!(n.line(&started(BACKGROUND_BASE)).is_some());
        assert!(n.line(&started(cc_core::workers::SCHEDULED_BASE)).is_none());
    }

    fn tool(worker: WorkerId, name: &str, args: serde_json::Value) -> AgentEvent {
        AgentEvent::Planned {
            worker,
            action: Action {
                action: ActionKind::Tool,
                name: Some(name.into()),
                args: Some(args),
                ..Action::default()
            },
            at: None,
        }
    }

    fn step(kind: ActionKind, say: Option<&str>) -> AgentEvent {
        AgentEvent::Planned {
            worker: 0,
            action: Action {
                action: kind,
                say: say.map(Into::into),
                ..Action::default()
            },
            at: None,
        }
    }

    fn with_say(mut e: AgentEvent, say: &str) -> AgentEvent {
        if let AgentEvent::Planned { action, .. } = &mut e {
            action.say = Some(say.into());
        }
        e
    }

    fn start(worker: WorkerId) -> AgentEvent {
        AgentEvent::Started {
            worker,
            prompt: "x".into(),
        }
    }

    fn reply(text: &str) -> AgentEvent {
        AgentEvent::Reply {
            worker: 0,
            text: text.into(),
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
    fn the_models_own_words_replace_the_fallback() {
        let mut n = Narrator::default();
        let search = with_say(
            tool(0, "web_search", json!({"query": "weather tomorrow"})),
            "Checking tomorrow's weather.",
        );
        assert_eq!(
            n.line(&search).as_deref(),
            Some("Checking tomorrow's weather.")
        );
        // The same tool again this turn: nothing, not even the fallback.
        assert!(
            n.line(&tool(0, "web_search", json!({"query": "b"})))
                .is_none()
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
        assert!(n.line(&step(ActionKind::Click, None)).is_none());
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
    fn a_multi_step_task_announces_once_and_wraps_up() {
        let mut n = Narrator::default();
        n.line(&start(0));
        let first = step(ActionKind::Click, Some("I'll add that to your notes file."));
        assert_eq!(
            n.line(&first).as_deref(),
            Some("I'll add that to your notes file.")
        );
        // Later steps' lines are dropped: one summary, not a running commentary.
        assert!(
            n.line(&step(ActionKind::Type, Some("Typing it in.")))
                .is_none()
        );
        assert!(n.line(&step(ActionKind::Key, None)).is_none());
        // The model forgot its wrap-up: "All done." fills in.
        assert_eq!(n.line(&reply("")).as_deref(), Some("All done."));
    }

    #[test]
    fn an_empty_answer_is_never_silence() {
        // Regression (2026-12-21): a correction answered with `done ""` said nothing.
        let mut n = Narrator::default();
        n.line(&start(0));
        assert!(n.line(&reply("")).unwrap().contains("say it another way"));
    }

    #[test]
    fn a_wrap_up_from_the_model_is_not_doubled() {
        let mut n = Narrator::default();
        n.line(&start(0));
        n.line(&step(ActionKind::Click, Some("I'll save that for you.")));
        assert!(n.line(&reply("All done, it's saved.")).is_none());
    }

    #[test]
    fn a_single_visible_step_stays_silent() {
        let mut n = Narrator::default();
        n.line(&start(0));
        assert!(n.line(&step(ActionKind::Key, None)).is_none());
        assert!(n.line(&reply("")).is_none());
    }

    #[test]
    fn a_lookup_alone_needs_no_wrap_up() {
        let mut n = Narrator::default();
        n.line(&start(0));
        n.line(&tool(0, "web_search", json!({"query": "a"})));
        assert!(n.line(&reply("")).is_none());
    }

    #[test]
    fn background_tasks_announce_the_start_and_failures_only() {
        let mut n = Narrator::default();
        let worker = BACKGROUND_BASE + 1;
        assert!(n.line(&start(worker)).unwrap().contains("background"));
        assert!(
            n.line(&tool(worker, "web_search", json!({"query": "x"})))
                .is_none()
        );
        let failed = AgentEvent::Error {
            worker,
            message: "model: request timed out after 60 s. Retry later".into(),
        };
        assert_eq!(
            n.line(&failed).as_deref(),
            Some("Your background task couldn't finish: model: request timed out after 60 s.")
        );
        let stopped = AgentEvent::Error {
            worker,
            message: CoreError::Cancelled.to_string(),
        };
        assert!(n.line(&stopped).is_none());
        assert!(n.line(&start(0)).is_none());
    }
}
