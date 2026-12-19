//! Reading a streamed Messages reply (`"stream": true`): text deltas as they come,
//! token counts from the start and end events.

use crate::http::SseEvent;
use cc_core::{CoreError, Result};
use serde_json::Value;

/// The reply so far.
#[derive(Debug, Default)]
pub struct Reply {
    pub text: String,
    /// Usage from `message_start` (input side) merged with `message_delta` (output).
    pub usage: Value,
    stop_reason: Option<String>,
}

impl Reply {
    /// Take in one event; returns new reply text, if any.
    pub fn on_event(&mut self, event: &SseEvent) -> Result<Option<String>> {
        let Ok(data) = serde_json::from_str::<Value>(&event.data) else {
            return Ok(None);
        };
        match data["type"].as_str().unwrap_or(&event.event) {
            "message_start" => self.usage = data["message"]["usage"].clone(),
            "content_block_delta" if data["delta"]["type"] == "text_delta" => {
                let text = data["delta"]["text"].as_str().unwrap_or_default();
                if !text.is_empty() {
                    self.text.push_str(text);
                    return Ok(Some(text.to_string()));
                }
            }
            "message_delta" => {
                if let Some(out) = data["usage"]["output_tokens"].as_u64()
                    && let Some(usage) = self.usage.as_object_mut()
                {
                    usage.insert("output_tokens".into(), out.into());
                }
                if let Some(reason) = data["delta"]["stop_reason"].as_str() {
                    self.stop_reason = Some(reason.to_string());
                }
            }
            "error" => {
                let message = data["error"]["message"].as_str().unwrap_or("stream error");
                return Err(CoreError::Model(message.to_string()));
            }
            _ => {}
        }
        Ok(None)
    }

    /// The whole reply text, or why there is none.
    pub fn finish(self) -> Result<String> {
        if self.text.is_empty() && self.stop_reason.as_deref() == Some("refusal") {
            return Err(CoreError::Model("the model declined this request".into()));
        }
        Ok(self.text)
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
    fn collects_text_and_usage() {
        let mut r = Reply::default();
        let events = [
            r#"{"type":"message_start","message":{"usage":{"input_tokens":10,"cache_read_input_tokens":4,"output_tokens":1}}}"#,
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"thinking"}}"#,
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hmm"}}"#,
            r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"{\"a\":"}}"#,
            r#"{"type":"ping"}"#,
            r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"1}"}}"#,
            r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":7}}"#,
        ];
        let pieces: Vec<String> = events
            .iter()
            .filter_map(|e| r.on_event(&ev(e)).unwrap())
            .collect();
        assert_eq!(pieces, ["{\"a\":", "1}"]);
        assert_eq!(r.usage["output_tokens"], 7);
        assert_eq!(r.usage["cache_read_input_tokens"], 4);
        assert_eq!(r.finish().unwrap(), "{\"a\":1}");
    }

    #[test]
    fn errors_and_refusals_fail() {
        let mut r = Reply::default();
        assert!(
            r.on_event(&ev(
                r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#
            ))
            .is_err()
        );
        let mut r = Reply::default();
        r.on_event(&ev(
            r#"{"type":"message_delta","delta":{"stop_reason":"refusal"}}"#,
        ))
        .unwrap();
        assert!(r.finish().is_err());
    }
}
