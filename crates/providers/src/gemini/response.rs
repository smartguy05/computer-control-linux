//! Reply parsing.

use cc_core::{CoreError, Result};
use serde_json::Value;

/// Join the text parts of the first candidate (skipping thought parts).
pub fn extract_text(reply: &Value) -> Result<String> {
    if let Some(reason) = reply["promptFeedback"]["blockReason"].as_str() {
        return Err(CoreError::Model(format!("request blocked: {reason}")));
    }
    let parts = reply["candidates"][0]["content"]["parts"]
        .as_array()
        .ok_or_else(|| CoreError::Model("reply has no candidates".into()))?;
    Ok(parts
        .iter()
        .filter(|p| p["thought"] != true)
        .filter_map(|p| p["text"].as_str())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_parts() {
        let r = json!({"candidates":[{"content":{"parts":[{"text":"x","thought":true},{"text":"y"}]}}]});
        assert_eq!(extract_text(&r).unwrap(), "y");
        assert!(extract_text(&json!({"promptFeedback":{"blockReason":"SAFETY"}})).is_err());
    }
}
