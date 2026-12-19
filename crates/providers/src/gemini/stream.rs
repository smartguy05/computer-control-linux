//! Reading a streamed `streamGenerateContent?alt=sse` reply: each event is a
//! partial `GenerateContentResponse`.

use crate::http::SseEvent;
use cc_core::{CoreError, Result};
use serde_json::Value;

/// The reply so far.
#[derive(Debug, Default)]
pub struct Reply {
    pub text: String,
    pub usage: Value,
}

impl Reply {
    /// Take in one event; returns new reply text, if any.
    pub fn on_event(&mut self, event: &SseEvent) -> Result<Option<String>> {
        let Ok(data) = serde_json::from_str::<Value>(&event.data) else {
            return Ok(None);
        };
        if let Some(message) = data["error"]["message"].as_str() {
            return Err(CoreError::Model(message.to_string()));
        }
        if let Some(reason) = data["promptFeedback"]["blockReason"].as_str() {
            return Err(CoreError::Model(format!("request blocked: {reason}")));
        }
        if data["usageMetadata"].is_object() {
            self.usage = data["usageMetadata"].clone();
        }
        let text: String = data["candidates"][0]["content"]["parts"]
            .as_array()
            .map(|parts| {
                parts
                    .iter()
                    .filter(|p| p["thought"] != true)
                    .filter_map(|p| p["text"].as_str())
                    .collect()
            })
            .unwrap_or_default();
        if text.is_empty() {
            return Ok(None);
        }
        self.text.push_str(&text);
        Ok(Some(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(data: &str) -> SseEvent {
        SseEvent {
            event: String::new(),
            data: data.into(),
        }
    }

    #[test]
    fn collects_parts_and_skips_thoughts() {
        let mut r = Reply::default();
        let events = [
            r#"{"candidates":[{"content":{"parts":[{"text":"plan","thought":true}]}}]}"#,
            r#"{"candidates":[{"content":{"parts":[{"text":"{\"a\""}]}}]}"#,
            r#"{"candidates":[{"content":{"parts":[{"text":":1}"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":5,"candidatesTokenCount":2}}"#,
        ];
        let pieces: Vec<String> = events
            .iter()
            .filter_map(|e| r.on_event(&ev(e)).unwrap())
            .collect();
        assert_eq!(pieces, ["{\"a\"", ":1}"]);
        assert_eq!(r.usage["candidatesTokenCount"], 2);
        assert_eq!(r.text, "{\"a\":1}");
    }

    #[test]
    fn blocked_requests_fail() {
        let mut r = Reply::default();
        assert!(
            r.on_event(&ev(r#"{"promptFeedback":{"blockReason":"SAFETY"}}"#))
                .is_err()
        );
    }
}
