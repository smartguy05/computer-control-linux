//! The set of tools available to an assistant, and running a `tool` step.

use super::Agent;
use super::turn::Turn;
use crate::action::Action;
use crate::error::Result;
use crate::event::AgentEvent;
use crate::prompt::ToolDoc;
use crate::traits::Tool;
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

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.tools.iter().map(|t| t.name()).collect()
    }
}

impl Agent {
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
        turn.status(&format!("Using {name}…"));
        let args = action.args.clone().unwrap_or(serde_json::Value::Null);
        match tool.run(args).await {
            Ok(out) => {
                turn.emit(AgentEvent::ToolOutput {
                    worker: turn.worker,
                    name: name.clone(),
                    message: out.message.clone(),
                    files: out.files.clone(),
                });
                let finish = out.finish;
                let message = out.message.clone();
                turn.record(action, format!("ok: {message}"));
                Ok(finish.then_some(message))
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
