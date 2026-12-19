//! Reading a streamed Chat Completions reply (`"stream": true`): `choices[0].delta`
//! pieces, then `[DONE]`. Usage comes in a last chunk when asked for.

use crate::http::SseEvent;
use cc_core::{CoreError, Result};
use serde_json::Value;

/// The reply so far.
#[derive(Debug, Default)]
pub struct Reply {
    pub text: String,
    pub usage: Value,
    refusal: String,
}

impl Reply {
    /// Take in one event; returns new reply text, if any.
    pub fn on_event(&mut self, event: &SseEvent) -> Result<Option<String>> {
        if event.data.trim() == "[DONE]" {
            return Ok(None);
        }
        let Ok(data) = serde_json::from_str::<Value>(&event.data) else {
            return Ok(None);
        };
        if let Some(message) = data["error"]["message"].as_str() {
            return Err(CoreError::Model(message.to_string()));
        }
        if data["usage"].is_object() {
            self.usage = data["usage"].clone();
        }
        let delta = &data["choices"][0]["delta"];
        if let Some(refusal) = delta["refusal"].as_str() {
            self.refusal.push_str(refusal);
        }
        let text: String = match &delta["content"] {
            Value::String(s) => s.clone(),
            Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect(),
            _ => String::new(),
        };
        if text.is_empty() {
            return Ok(None);
        }
        self.text.push_str(&text);
        Ok(Some(text))
    }

    /// The whole reply text, or why there is none.
    pub fn finish(self) -> Result<String> {
        if self.text.is_empty() && !self.refusal.is_empty() {
            return Err(CoreError::Model(format!(
                "the model declined: {}",
                self.refusal
            )));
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
    fn collects_deltas_and_usage() {
        let mut r = Reply::default();
        let events = [
            r#"{"choices":[{"index":0,"delta":{"role":"assistant","content":""}}]}"#,
            r#"{"choices":[{"index":0,"delta":{"content":"{\"a\""}}]}"#,
            r#"{"choices":[{"index":0,"delta":{"content":":1}"},"finish_reason":null}]}"#,
            r#"{"choices":[],"usage":{"prompt_tokens":9,"completion_tokens":3}}"#,
            "[DONE]",
        ];
        let pieces: Vec<String> = events
            .iter()
            .filter_map(|e| r.on_event(&ev(e)).unwrap())
            .collect();
        assert_eq!(pieces, ["{\"a\"", ":1}"]);
        assert_eq!(r.usage["completion_tokens"], 3);
        assert_eq!(r.finish().unwrap(), "{\"a\":1}");
    }

    #[test]
    fn errors_and_refusals_fail() {
        let mut r = Reply::default();
        assert!(
            r.on_event(&ev(r#"{"error":{"message":"model overloaded"}}"#))
                .is_err()
        );
        let mut r = Reply::default();
        r.on_event(&ev(r#"{"choices":[{"delta":{"refusal":"no"}}]}"#))
            .unwrap();
        assert!(r.finish().is_err());
    }
}
