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
//! - Background tasks announce their start and any failure in a few words
//!   ([`BACKGROUND_FAILED`]); the hand-off speaks the end in one short line
//!   (`background::ending::end_line`). Their steps and their own `say` stay
//!   quiet; only an approval is asked aloud, in plain words (B2).
//! - With `voice.narrate_steps`, each step of the primary (foreground)
//!   assistant is announced; an extra assistant's steps are not.
//!
//! Single visible steps (open a tab, move a window) stay silent.

pub mod cue;
pub mod failure;
pub mod steps;

use cc_core::CoreError;
use cc_core::action::{Action, ActionKind};
use cc_core::event::{AgentEvent, StepPlan, WorkerId};
use cc_core::spoken::{MAX_WORDS, announcement, brief, speakable};
use cc_core::traits::Confirm;
use cc_core::workers::{BACKGROUND_TOOL, is_background, is_handed, is_scheduled};
use std::collections::{HashMap, HashSet};

/// The foreground assistant, the only one whose steps are announced.
const PRIMARY: WorkerId = 0;

/// Said when a background task fails: one plain sentence (its error, often
/// technical, is in the panel).
pub const BACKGROUND_FAILED: &str = "Sorry, your background task couldn't finish.";

/// Said when a turn ended with nothing done and nothing said: never silence.
/// The session holds it back while the memory may still answer.
pub const ANOTHER_WAY: &str =
    "Sorry, I'm not sure what to do with that. Could you say it another way?";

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
    /// The app told the user what a tool set up.
    confirmed: bool,
}

/// Remembers each worker's turn, so lines are not repeated.
#[derive(Default)]
pub struct Narrator {
    turns: HashMap<WorkerId, TurnState>,
    /// `voice.narrate_steps`: announce on-screen steps, except the ones the
    /// agent asks about or refuses (`AgentEvent::Planned`'s plan; see [`steps`]).
    steps: bool,
    /// The last line returned was a step announcement (paced by the caller).
    announced: bool,
}

impl Narrator {
    /// A narrator that also announces each on-screen step before it runs
    /// (`voice.narrate_steps`), except steps the agent asks about anyway.
    pub fn with_steps() -> Self {
        Self {
            steps: true,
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
                // One a tool started was confirmed by the tool, when he asked.
                (is_background(worker) && !is_scheduled(worker) && !is_handed(worker))
                    .then(|| "Okay, I'm working on that in the background.".to_string())
            }
            AgentEvent::Finished { .. } => {
                self.turns.remove(&worker);
                None
            }
            AgentEvent::Error { message, .. } if is_background(worker) => {
                (*message != CoreError::Cancelled.to_string()).then(|| BACKGROUND_FAILED.into())
            }
            // The back desk is never on screen, but a running commentary while the
            // user works would be noise. Approvals are asked aloud elsewhere.
            _ if is_background(worker) => None,
            AgentEvent::ToolOutput { confirm, .. } if *confirm != Confirm::Model => {
                self.turns.entry(worker).or_default().confirmed = true;
                None
            }
            AgentEvent::Planned { action, plan, .. } => self.planned(worker, action, *plan),
            AgentEvent::Reply { text, .. } => {
                let t = self.turns.get(&worker)?;
                if !text.trim().is_empty() {
                    return None;
                }
                match (t.said, t.acted) {
                    // "Okay, I'll remind you …" was the answer.
                    _ if t.confirmed => None,
                    (true, true) => Some("All done.".to_string()),
                    // Nothing done, nothing said: an empty answer must not be silence.
                    (false, false) => Some(ANOTHER_WAY.to_string()),
                    // A single visible step speaks for itself; a lookup was said.
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn planned(&mut self, worker: WorkerId, action: &Action, plan: StepPlan) -> Option<String> {
        // Only the assistant he is waiting for: an extra one sharing the
        // screen keeps its steps to itself (background ones never get here).
        let steps = self.steps && worker == PRIMARY;
        let t = self.turns.entry(worker).or_default();
        // It will not run (the screen cannot be seen, a secret): its `say`
        // ("Opening your email.") would announce what never happens.
        if plan == StepPlan::Refused {
            return None;
        }
        if action.action == ActionKind::Tool {
            let name = action.name.clone().unwrap_or_default();
            let line = match &action.say {
                // The app says what these set up, once they did.
                Some(_) if confirms_itself(&name, action.args.as_ref()) => None,
                Some(say) => Some(announcement(say)),
                None => tool_line(&name, action.args.as_ref()).or_else(|| {
                    let line = steps.then(|| steps::step_line(action)).flatten();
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
                return Some(announcement(say));
            }
            _ => {}
        }
        // `narrate_steps`: announce it, unless the question will say it or
        // it will not run at all (the agent's own word on both).
        if !steps || plan != StepPlan::Runs {
            return None;
        }
        let line = steps::step_line(action)?;
        t.said = true;
        self.announced = true;
        Some(line)
    }
}

/// Whether `tool` tells the user itself what it set up ([`Confirm::Say`]): a
/// `say` before it would tell him twice, or of a task that never starts.
fn confirms_itself(tool: &str, args: Option<&serde_json::Value>) -> bool {
    let op = args.and_then(|a| a["op"].as_str());
    tool == BACKGROUND_TOOL || tool == "schedule" && op != Some("list")
}

/// The fallback line while `tool` runs. `None` for tools whose result appears on
/// screen at once, or that finish too fast to need it.
fn tool_line(tool: &str, args: Option<&serde_json::Value>) -> Option<String> {
    Some(match tool {
        "calculator" | "open" | "open_app" | "hand_off" | "recall" | "schedule" | "background"
        | "wait_for" => {
            return None;
        }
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

/// What a tool just set up (scheduled with its time, cancelled, handed over),
/// in the tool's own few words ([`Confirm::Say`]), bounded here once more.
/// Always said aloud, by the app and not the model, so a misheard time is
/// noticed. The tool's whole message is never spoken.
pub fn confirmation(event: &AgentEvent) -> Option<String> {
    match event {
        AgentEvent::ToolOutput {
            confirm: Confirm::Say(line),
            ..
        } => {
            // Within the limit it is one sentence already, whatever full
            // stops a name in it has ("Dr. J. Lee").
            let line = speakable(line);
            let line = if line.split_whitespace().count() <= MAX_WORDS {
                line
            } else {
                brief(&line, MAX_WORDS)
            };
            Some(line).filter(|l| !l.trim().is_empty())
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
