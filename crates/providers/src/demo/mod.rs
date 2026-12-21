//! Offline demo model: canned replies so the app can be tried without an API key
//! (`cclinux --demo`). Mirrors airglide's `--demo` preview.

use async_trait::async_trait;
use cc_core::Result;
use cc_core::traits::{ChatModel, StepRequest};
use serde_json::json;

/// Keyword-driven fake model.
pub struct DemoModel;

fn reply(req: &StepRequest) -> serde_json::Value {
    let user = req.user.to_lowercase();
    let request = user
        .rsplit("user request:")
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    let first_step = !user.contains("already done this turn");
    let has_tool = |name: &str| req.system.contains(&format!("- {name}:"));
    if !first_step {
        // Use the original text so file paths keep their case.
        let last = req
            .user
            .lines()
            .rev()
            .find(|l| l.contains(" -> "))
            .unwrap_or("");
        let outcome = last.split(" -> ").nth(1).unwrap_or("done");
        return json!({"action":"done","message": format!("Demo finished. Last step: {outcome}")});
    }
    if request.contains("chart") && has_tool("chart") {
        return json!({"action":"tool","name":"chart","args":{
            "kind": if request.contains("pie") { "pie" } else { "bar" },
            "title":"Demo sales","labels":["Q1","Q2","Q3","Q4"],"values":[12,19,7,15]}});
    }
    if request.contains("diagram") && has_tool("diagram") {
        return json!({"action":"tool","name":"diagram","args":{
            "title":"Demo flow","nodes":["Mic","Speech to text","Model","Desktop"],
            "edges":[[0,1],[1,2],[2,3]]}});
    }
    if (request.contains("calc") || request.contains("what is")) && has_tool("calculator") {
        return json!({"action":"tool","name":"calculator","args":{"expression":"(7+8)*9"}});
    }
    if req.image.is_some() && (request.contains("where") || request.contains("show")) {
        return json!({"action":"highlight","x":0.4,"y":0.4,"width":0.2,"height":0.2,
            "message":"Demo mode: this is where I would point."});
    }
    let key_set = cc_core::app::current().command("key set anthropic");
    json!({"action":"done","message": format!(
        "This is the offline demo. Add an API key with `{key_set}` (or openai, gemini) to talk to a real model.")})
}

#[async_trait]
impl ChatModel for DemoModel {
    fn name(&self) -> String {
        "demo".into()
    }
    fn supports_vision(&self) -> bool {
        true
    }
    async fn complete(&self, request: &StepRequest) -> Result<String> {
        Ok(reply(request).to_string())
    }
    /// A few characters at a time, like a real model writing.
    async fn complete_streaming(
        &self,
        request: &StepRequest,
        on_text: &mut (dyn for<'s> FnMut(&'s str) + Send),
    ) -> Result<String> {
        let whole = reply(request).to_string();
        let chars: Vec<char> = whole.chars().collect();
        for piece in chars.chunks(6) {
            on_text(&piece.iter().collect::<String>());
            tokio::time::sleep(std::time::Duration::from_millis(15)).await;
        }
        Ok(whole)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_then_finish() {
        let mut req = StepRequest::text("Tools:\n- chart: x", "User request: make a pie chart");
        assert_eq!(reply(&req)["args"]["kind"], "pie");
        req.user =
            "Already done this turn:\n1. {} -> ok: saved\nUser request: make a pie chart".into();
        assert_eq!(reply(&req)["action"], "done");
    }
}
