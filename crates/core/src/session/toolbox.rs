//! The set of tools available to an assistant.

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
