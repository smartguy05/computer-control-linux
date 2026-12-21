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
pub mod steps;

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
    /// The step before, for deciding which steps are asked about.
    previous: Option<Action>,
}

/// Remembers each worker's turn, so lines are not repeated.
#[derive(Default)]
pub struct Narrator {
    turns: HashMap<WorkerId, TurnState>,
    /// `voice.narrate_steps`: announce on-screen steps, except the ones asked
    /// about under this policy (see [`steps`]).
    steps: Option<cc_core::config::ConfirmPolicy>,
    /// The last line returned was a step announcement (paced by the caller).
    announced: bool,
}

impl Narrator {
    /// A narrator that also announces each on-screen step before it runs
    /// (`voice.narrate_steps`), except steps `policy` asks about anyway.
    pub fn with_steps(policy: cc_core::config::ConfirmPolicy) -> Self {
        Self {
            steps: Some(policy),
            ..Self::default()
        }
    }

    /// Whether the last line [`line`](Self::line) gave was a step announcement
    /// ([`steps::StepPacer`] may drop it when speech is behind).
    pub fn was_step(&self) -> bool {
        self.announced
    }

    /// The line to speak for `event`, if any.
    pub fn line(&mut self, event: &AgentEvent) -> Option<String> {
        self.announced = false;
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
        let steps = self.steps;
        let t = self.turns.entry(worker).or_default();
        let previous = t.previous.replace(action.clone());
        if action.action == ActionKind::Tool {
            let name = action.name.clone().unwrap_or_default();
            let line = match &action.say {
                Some(say) => Some(say.clone()),
                None => tool_line(&name, action.args.as_ref()).or_else(|| {
                    let line = steps.and_then(|_| steps::step_line(action));
                    self.announced = line.is_some();
                    line
                }),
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
                return Some(say.clone());
            }
            _ => {}
        }
        // `narrate_steps`: announce it, unless the question will say it.
        let policy = steps?;
        if asked(policy, action, previous.as_ref()) {
            return None;
        }
        let line = steps::step_line(action)?;
        t.said = true;
        self.announced = true;
        Some(line)
    }
}

/// Whether `policy` asks about `action` before it runs (the agent loop's rule
/// in `cc_core::session::input`): every input step under `every`, the
/// reviewed and high-risk ones under `risky`.
fn asked(
    policy: cc_core::config::ConfirmPolicy,
    action: &Action,
    previous: Option<&Action>,
) -> bool {
    use cc_core::config::ConfirmPolicy;
    match policy {
        ConfirmPolicy::Every => action.action.needs_input(),
        ConfirmPolicy::Risky => cc_core::action::risk::risky_review(action, previous).is_some(),
        ConfirmPolicy::Never => false,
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
mod tests;
