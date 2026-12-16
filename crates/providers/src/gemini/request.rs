//! Request body construction (pure, unit-tested).

use base64::Engine;
use cc_core::traits::{Role, StepRequest};
use serde_json::{Value, json};

/// Build a `generateContent` body.
pub fn build_body(req: &StepRequest) -> Value {
    let mut contents: Vec<Value> = req
        .history
        .iter()
        .map(|t| {
            let role = match t.role {
                Role::User => "user",
                Role::Assistant => "model",
            };
            json!({"role": role, "parts": [{"text": t.text}]})
        })
        .collect();
    let mut parts = Vec::new();
    if let Some(img) = &req.image {
        let data = base64::engine::general_purpose::STANDARD.encode(&img.jpeg);
        parts.push(json!({"inlineData":{"mimeType":"image/jpeg","data":data}}));
    }
    parts.push(json!({"text": req.user}));
    contents.push(json!({"role":"user","parts": parts}));
    let mut config = json!({"maxOutputTokens": req.max_tokens});
    if req.json {
        config["responseMimeType"] = json!("application/json");
    }
    json!({
        "systemInstruction": {"parts":[{"text": req.system}]},
        "contents": contents,
        "generationConfig": config,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::traits::{ChatTurn, ImagePart};

    #[test]
    fn builds_body() {
        let mut req = StepRequest::text("sys", "hi");
        req.history = vec![ChatTurn {
            role: Role::Assistant,
            text: "a".into(),
        }];
        req.image = Some(ImagePart {
            jpeg: vec![1, 2, 3],
            width: 1,
            height: 1,
        });
        let b = build_body(&req);
        assert_eq!(b["systemInstruction"]["parts"][0]["text"], "sys");
        assert_eq!(b["contents"][0]["role"], "model");
        assert_eq!(b["contents"][1]["parts"][0]["inlineData"]["data"], "AQID");
        assert_eq!(
            b["generationConfig"]["responseMimeType"],
            "application/json"
        );
    }
}
