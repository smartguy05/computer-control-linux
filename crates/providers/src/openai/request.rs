//! Request body construction (pure, unit-tested).

use base64::Engine;
use cc_core::traits::{Role, StepRequest};
use serde_json::{Value, json};

/// Build a Chat Completions body. `official` enables OpenAI-only fields.
pub fn build_body(model: &str, req: &StepRequest, official: bool) -> Value {
    let mut messages = vec![json!({"role":"system","content": req.system})];
    for t in &req.history {
        let role = match t.role {
            Role::User => "user",
            Role::Assistant => "assistant",
        };
        messages.push(json!({"role": role, "content": t.text}));
    }
    let mut parts = vec![json!({"type":"text","text": req.user})];
    if let Some(img) = &req.image {
        let data = base64::engine::general_purpose::STANDARD.encode(&img.jpeg);
        parts.push(json!({"type":"image_url","image_url":{"url": format!("data:image/jpeg;base64,{data}")}}));
    }
    messages.push(json!({"role":"user","content": parts}));
    let mut body = json!({"model": model, "messages": messages});
    if official {
        body["max_completion_tokens"] = json!(req.max_tokens);
    } else {
        body["max_tokens"] = json!(req.max_tokens);
    }
    if req.json {
        body["response_format"] = json!({"type":"json_object"});
    }
    body
}

/// Add the speed settings (`reasoning_effort`, `service_tier`). Only for OpenAI's
/// own API: compatible servers may reject unknown fields.
pub fn apply_tuning(body: &mut Value, t: cc_core::config::Tuning, official: bool) {
    use cc_core::config::Effort;
    if !official {
        return;
    }
    let effort = match t.effort {
        Effort::Default => None,
        Effort::None => Some("none"),
        Effort::Minimal => Some("minimal"),
        Effort::Low => Some("low"),
        Effort::Medium => Some("medium"),
        Effort::High => Some("high"),
        Effort::Xhigh | Effort::Max => Some("xhigh"),
    };
    if let Some(e) = effort {
        body["reasoning_effort"] = json!(e);
    }
    if t.priority {
        body["service_tier"] = json!("priority");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::traits::ImagePart;

    #[test]
    fn builds_body() {
        let mut req = StepRequest::text("sys", "hi");
        req.image = Some(ImagePart {
            jpeg: vec![1, 2, 3],
            width: 1,
            height: 1,
        });
        let b = build_body("gpt-x", &req, true);
        assert_eq!(b["messages"][0]["role"], "system");
        assert_eq!(
            b["messages"][1]["content"][1]["image_url"]["url"],
            "data:image/jpeg;base64,AQID"
        );
        assert_eq!(b["max_completion_tokens"], 1024);
        assert_eq!(b["response_format"]["type"], "json_object");
        let local = build_body("llava", &req, false);
        assert_eq!(local["max_tokens"], 1024);
        assert!(local.get("max_completion_tokens").is_none());
    }

    #[test]
    fn tuning_sets_effort_and_tier_on_openai_only() {
        use cc_core::config::{Effort, Tuning};
        let req = StepRequest::text("sys", "hi");
        let mut b = build_body("m", &req, true);
        apply_tuning(&mut b, Tuning::default(), true);
        assert!(b.get("reasoning_effort").is_none() && b.get("service_tier").is_none());
        let fast = Tuning {
            effort: Effort::Low,
            priority: true,
        };
        apply_tuning(&mut b, fast, true);
        assert_eq!(b["reasoning_effort"], "low");
        assert_eq!(b["service_tier"], "priority");
        let mut local = build_body("m", &req, false);
        apply_tuning(&mut local, fast, false);
        assert!(local.get("reasoning_effort").is_none());
        let mut max = build_body("m", &req, true);
        apply_tuning(
            &mut max,
            Tuning {
                effort: Effort::Max,
                priority: false,
            },
            true,
        );
        assert_eq!(max["reasoning_effort"], "xhigh");
    }
}
