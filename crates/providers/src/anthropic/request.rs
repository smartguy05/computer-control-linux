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
    json!({
        "model": model,
        "max_tokens": req.max_tokens,
        "system": req.system,
        "messages": messages,
    })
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
        assert_eq!(body["system"], "sys");
        assert_eq!(body["messages"][1]["role"], "assistant");
        let last = &body["messages"][2]["content"];
        assert_eq!(last[0]["source"]["data"], "AQID");
        assert_eq!(last[1]["text"], "now");
    }
}
