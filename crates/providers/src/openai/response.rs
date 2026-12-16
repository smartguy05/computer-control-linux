//! Reply parsing.

use cc_core::{CoreError, Result};
use serde_json::Value;

/// Text of the first choice. Content may be a string or an array of parts.
pub fn extract_text(reply: &Value) -> Result<String> {
    let message = &reply["choices"][0]["message"];
    if let Some(refusal) = message["refusal"].as_str() {
        return Err(CoreError::Model(format!("the model declined: {refusal}")));
    }
    match &message["content"] {
        Value::String(s) => Ok(s.clone()),
        Value::Array(parts) => Ok(parts.iter().filter_map(|p| p["text"].as_str()).collect()),
        _ => Err(CoreError::Model("reply has no message content".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_string_and_parts() {
        assert_eq!(
            extract_text(&json!({"choices":[{"message":{"content":"x"}}]})).unwrap(),
            "x"
        );
        let parts =
            json!({"choices":[{"message":{"content":[{"type":"text","text":"a"},{"text":"b"}]}}]});
        assert_eq!(extract_text(&parts).unwrap(), "ab");
        assert!(extract_text(&json!({"choices":[]})).is_err());
    }
}
