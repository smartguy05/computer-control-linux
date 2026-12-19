//! OpenAI's Decisions API: typed answers about text, much faster than a chat call.
//! Used for one `predicate` question at a time (a probability that it is true).

use crate::http;
use async_trait::async_trait;
use cc_core::traits::Judge;
use cc_core::{CoreError, Result};
use serde_json::{Value, json};

pub struct Decisions {
    key: String,
    model: String,
    base: String,
}

impl Decisions {
    pub fn new(key: String, model: String, base: Option<String>) -> Self {
        Self {
            key,
            model,
            base: base
                .unwrap_or_else(|| super::DEFAULT_BASE.into())
                .trim_end_matches('/')
                .to_string(),
        }
    }
}

/// The request body for one predicate question about `input`.
pub fn body(model: &str, input: &str, question: &str) -> Value {
    json!({
        "model": model,
        "input": input,
        "questions": [{"type": "predicate", "name": "answer", "instructions": question}],
    })
}

/// The probability in a reply; an error for a refusal or anything unexpected.
pub fn probability(reply: &Value) -> Result<f32> {
    let answer = &reply["answers"][0];
    match answer["type"].as_str() {
        Some("predicate") => answer["probability"]
            .as_f64()
            .map(|p| p.clamp(0.0, 1.0) as f32)
            .ok_or_else(|| CoreError::Model("decision without a probability".into())),
        Some("refusal") => Err(CoreError::Model("the decision was refused".into())),
        _ => Err(CoreError::Model("no decision in the reply".into())),
    }
}

#[async_trait]
impl Judge for Decisions {
    async fn probability(&self, input: &str, question: &str) -> Result<f32> {
        let headers = [("authorization", format!("Bearer {}", self.key))];
        let reply = http::post_json(
            &format!("{}/decisions", self.base),
            &headers,
            &body(&self.model, input, question),
        )
        .await?;
        let u = &reply["usage"];
        http::log_tokens(
            &format!("openai/{}", self.model),
            &u["input_tokens"],
            &u["input_tokens_details"]["cached_tokens"],
            &u["output_tokens"],
        );
        probability(&reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_probability_and_refusals() {
        let r = json!({"answers":[{"type":"predicate","name":"answer","probability":0.83}]});
        assert!((probability(&r).unwrap() - 0.83).abs() < 1e-6);
        let r = json!({"answers":[{"type":"refusal","name":"answer"}]});
        assert!(probability(&r).is_err());
        assert!(probability(&json!({"error":{"message":"x"}})).is_err());
    }
}
