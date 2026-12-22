//! Request body construction (pure, unit-tested).

use base64::Engine;
use cc_core::traits::{Role, StepRequest};
use serde_json::{Value, json};

/// Build the Messages API body. The screenshot goes before the text, as Anthropic recommends.
pub fn build_body(model: &str, req: &StepRequest) -> Value {
    let mut messages: Vec<Value> = req
        .history
        .iter()
        .map(|t| {
            let role = match t.role {
                Role::User => "user",
                Role::Assistant => "assistant",
            };
            json!({"role": role, "content": t.text})
        })
        .collect();
    let mut content = Vec::new();
    if let Some(img) = &req.image {
        let data = base64::engine::general_purpose::STANDARD.encode(&img.jpeg);
        content.push(json!({"type":"image","source":{"type":"base64","media_type":"image/jpeg","data":data}}));
    }
    content.push(json!({"type":"text","text": req.user}));
    messages.push(json!({"role":"user","content": content}));
    let mut body = json!({
        "model": model,
        "max_tokens": req.max_tokens,
        "messages": messages,
    });
    // The system prompt stays the same from step to step: one cache breakpoint
    // on it (prompt caching; the prefix is tools, then system). The per-step
    // user message never repeats, so nothing after it is marked. An empty text
    // block cannot be cached, so an empty prompt is sent as before.
    body["system"] = if req.system.is_empty() {
        json!(req.system)
    } else {
        json!([{
            "type": "text",
            "text": req.system,
            "cache_control": {"type": "ephemeral"},
        }])
    };
    body
}

/// Add the speed settings: `output_config.effort`, and `speed: "fast"` (fast mode,
/// premium price; only some models have it, see `Anthropic::complete`).
pub fn apply_tuning(body: &mut Value, t: cc_core::config::Tuning) {
    use cc_core::config::Effort;
    let effort = match t.effort {
        Effort::Default => None,
        Effort::None | Effort::Minimal | Effort::Low => Some("low"),
        Effort::Medium => Some("medium"),
        Effort::High => Some("high"),
        Effort::Xhigh => Some("xhigh"),
        Effort::Max => Some("max"),
    };
    if let Some(e) = effort {
        body["output_config"] = json!({"effort": e});
    }
    if t.priority {
        body["speed"] = json!("fast");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::traits::{ChatTurn, ImagePart};

    #[test]
    fn builds_body_with_history_and_image() {
        let mut req = StepRequest::text("sys", "now");
        req.history = vec![
            ChatTurn {
                role: Role::User,
                text: "q".into(),
            },
            ChatTurn {
                role: Role::Assistant,
                text: "a".into(),
            },
        ];
        req.image = Some(ImagePart {
            jpeg: vec![1, 2, 3],
            width: 1,
            height: 1,
        });
        let body = build_body("claude-x", &req);
        assert_eq!(body["system"][0]["text"], "sys");
        assert_eq!(body["messages"][1]["role"], "assistant");
        let last = &body["messages"][2]["content"];
        assert_eq!(last[0]["source"]["data"], "AQID");
        assert_eq!(last[1]["text"], "now");
    }

    /// Prompt caching (platform.claude.com/docs/en/build-with-claude/prompt-caching,
    /// read 2026-12-22): an explicit breakpoint on the system prompt, the part
    /// that stays the same from step to step (the per-step user message changes,
    /// so automatic caching's breakpoint on the last block would never hit).
    /// The model sees exactly the same text.
    #[test]
    fn the_system_prompt_is_one_cached_block_with_the_same_text() {
        let req = StepRequest::text("You are an assistant.\nRules…", "now");
        let body = build_body("claude-x", &req);
        assert_eq!(
            body["system"],
            serde_json::json!([{
                "type": "text",
                "text": "You are an assistant.\nRules…",
                "cache_control": {"type": "ephemeral"}
            }])
        );
        // No top-level (automatic) breakpoint, and nothing else marked.
        assert!(body.get("cache_control").is_none());
        assert!(!body["messages"].to_string().contains("cache_control"));
    }

    #[test]
    fn an_empty_system_prompt_is_not_sent_as_a_cached_block() {
        // The API refuses to cache an empty text block.
        let body = build_body("claude-x", &StepRequest::text("", "hi"));
        assert!(!body.to_string().contains("cache_control"), "{body}");
    }

    #[test]
    fn tuning_sets_effort_and_fast_mode() {
        use cc_core::config::{Effort, Tuning};
        let req = StepRequest::text("sys", "hi");
        let mut b = build_body("m", &req);
        apply_tuning(&mut b, Tuning::default());
        assert!(b.get("output_config").is_none() && b.get("speed").is_none());
        apply_tuning(
            &mut b,
            Tuning {
                effort: Effort::Minimal,
                priority: true,
            },
        );
        assert_eq!(b["output_config"]["effort"], "low");
        assert_eq!(b["speed"], "fast");
    }
}
