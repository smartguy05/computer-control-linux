//! `recall`: search what is remembered about the user.

use async_trait::async_trait;
use cc_core::memory::Memory;
use cc_core::traits::{Tool, ToolOutput};
use cc_core::{CoreError, Result};
use std::sync::Arc;

pub struct Recall(pub Arc<Memory>);

#[async_trait]
impl Tool for Recall {
    fn name(&self) -> &'static str {
        "recall"
    }
    fn usage(&self) -> &'static str {
        r#"look up what is remembered about the user: facts, routines, how-tos, and the files, apps and sites they use most. Only when it is not in front of you already. args: {"query":"car"} (an empty query lists the most used)"#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let query = args["query"].as_str().unwrap_or_default().to_string();
        let memory = self.0.clone();
        let message = tokio::task::spawn_blocking(move || memory.recall(&query))
            .await
            .map_err(|e| CoreError::tool("recall", e.to_string()))?;
        Ok(ToolOutput {
            message,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::memory::NewEntry;
    use serde_json::json;

    #[tokio::test]
    async fn looks_things_up() {
        let dir = tempfile::tempdir().unwrap();
        let memory = Arc::new(Memory::open(dir.path(), &Default::default()));
        memory
            .save(NewEntry {
                text: "Drives a Subaru".into(),
                ..Default::default()
            })
            .unwrap();
        let tool = Recall(memory);
        let hit = tool.run(json!({"query": "the subaru"})).await.unwrap();
        assert!(hit.message.contains("Drives a Subaru"));
        let miss = tool.run(json!({"query": "zebra"})).await.unwrap();
        assert!(miss.message.starts_with("Nothing"));
    }
}
