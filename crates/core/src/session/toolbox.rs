//! The set of tools available to an assistant, and running a `tool` step.

use super::Agent;
use super::turn::Turn;
use crate::action::{Action, ActionKind};
use crate::error::Result;
use crate::event::AgentEvent;
use crate::prompt::ToolDoc;
use crate::traits::{Confirm, Tool};
use crate::transfer::WAIT_FOR_TOOL;
use crate::workers::{Asked, BACKGROUND_TASKS_TOOL, BACKGROUND_TOOL, Telling};
use std::sync::Arc;

/// Registered tools, looked up by name.
#[derive(Clone, Default)]
pub struct ToolBox {
    tools: Vec<Arc<dyn Tool>>,
}

impl ToolBox {
    pub fn new(tools: Vec<Arc<dyn Tool>>) -> Self {
        Self { tools }
    }

    pub fn get(&self, name: &str) -> Option<&Arc<dyn Tool>> {
        self.tools.iter().find(|t| t.name() == name)
    }

    /// Docs for the system prompt.
    pub fn docs(&self) -> Vec<ToolDoc> {
        self.tools
            .iter()
            .map(|t| ToolDoc {
                name: t.name().into(),
                usage: t.usage().into(),
            })
            .collect()
    }

    /// Without the tools a live voice session cannot use: `wait_for` would keep
    /// the conversation waiting, `background` needs
    /// the user's own words, which come too late there (after the call), and so
    /// does stopping a task with `background_tasks`: the live prompt says how
    /// he can.
    pub fn for_live(&self) -> Self {
        let mut tools = self.tools.clone();
        let left_out = [BACKGROUND_TOOL, BACKGROUND_TASKS_TOOL, WAIT_FOR_TOOL];
        tools.retain(|t| !left_out.contains(&t.name()));
        Self { tools }
    }

    /// These tools and `tool`.
    pub fn with(mut self, tool: Arc<dyn Tool>) -> Self {
        self.tools.push(tool);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.tools.iter().map(|t| t.name()).collect()
    }
}

/// Whether `action` works on the desktop in front of him: input, or opening
/// something there.
fn uses_screen(action: &Action) -> bool {
    action.action.needs_input()
        || action.action == ActionKind::Tool
            && matches!(action.name.as_deref(), Some("open" | "open_app"))
}

impl Agent {
    /// The user's own words for this turn.
    pub(super) fn asked(&self, turn: &Turn<'_>) -> Asked {
        let asked = match &turn.moved {
            Some((task, said)) => Asked::moved(turn.worker, task, said, &turn.heard),
            None => Asked::at(
                turn.worker,
                turn.request,
                &turn.heard,
                self.history.exchanges(),
                turn.began,
            ),
        };
        asked.on_his_screen(turn.steps.iter().any(|s| uses_screen(&s.action)))
    }

    /// What the step's message says when he asked for the background and
    /// this assistant can start a task there: the way does not get lost in a
    /// question and its answer.
    pub(super) fn background_note(&self, turn: &Turn<'_>) -> Option<&'static str> {
        let asked = self.asked(turn);
        (turn.worker == 0
            && self.tools.get(BACKGROUND_TOOL).is_some()
            && asked.keeps_background(self.settings.by_context)
            && !asked.names_a_time())
        .then_some(crate::prompt::BACKGROUND_NOTE)
    }

    /// Run one `tool` step. Returns `Some(answer)` when the tool ends the turn.
    pub(super) async fn run_tool(
        &self,
        turn: &mut Turn<'_>,
        action: Action,
    ) -> Result<Option<String>> {
        let name = action.name.clone().unwrap_or_default();
        let Some(tool) = self.tools.get(&name) else {
            let known = self.tools.names().join(", ");
            turn.record(action, format!("unknown tool; available: {known}"));
            return Ok(None);
        };
        // A file's own link downloads it: asked like a click that does.
        if self.cleared(turn, &action).await?.is_none() {
            return Ok(None);
        }
        turn.status(&format!("Using {name}…"));
        let args = action.args.clone().unwrap_or(serde_json::Value::Null);
        let asked = self.asked(turn);
        // A Stop does not wait for the tool, and what it finds is not said.
        // What it hands to the background begins after its output is sent.
        let telling = Telling::begin();
        let run = telling.during(tool.run_for(args, &asked));
        match turn.unless_stopped(run).await? {
            Ok(out) => {
                for task in telling.tasks() {
                    turn.emit(AgentEvent::Handed {
                        worker: turn.worker,
                        task,
                    });
                }
                turn.emit(AgentEvent::ToolOutput {
                    worker: turn.worker,
                    name: name.clone(),
                    message: out.message.clone(),
                    files: out.files.clone(),
                    confirm: out.confirm.clone(),
                });
                drop(telling);
                turn.record(action, format!("ok: {}", out.message));
                Ok(out.finish.then_some(match out.confirm {
                    Confirm::Model => out.message,
                    // The app says it, in its own few words.
                    Confirm::Say(_) => String::new(),
                }))
            }
            // The computer is locked (the launcher refuses): as for input, the
            // plain refusal once, then the end; the desktop's words go to the log.
            Err(e) if let Some(reason) = e.screen_block() => {
                super::observe::unseen(turn, action, reason, &format!("{e:?}"))?;
                Ok(None)
            }
            Err(e) => {
                turn.record(action, format!("failed: {e}"));
                Ok(None)
            }
        }
    }
}
