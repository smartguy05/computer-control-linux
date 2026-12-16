//! Reply parsing.

use cc_core::{CoreError, Result};
use serde_json::Value;

/// Concatenate the `text` blocks of a Messages API reply.
pub fn extract_text(reply: &Value) -> Result<String> {
    let blocks = reply["content"]
        .as_array()
        .ok_or_else(|| CoreError::Model("reply has no content".into()))?;
    let text: String = blocks
        .iter()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .collect();
    if text.is_empty() && reply["stop_reason"] == "refusal" {
        return Err(CoreError::Model("the model declined this request".into()));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn joins_text_blocks() {
        let r = json!({"content":[{"type":"thinking","thinking":"…"},{"type":"text","text":"{\"a\":"},{"type":"text","text":"1}"}]});
        assert_eq!(extract_text(&r).unwrap(), "{\"a\":1}");
        assert!(extract_text(&json!({})).is_err());
    }
}
