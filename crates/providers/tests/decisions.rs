//! OpenAI's Decisions API on the wire.

use cc_core::traits::Judge;
use cc_providers::openai::Decisions;
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn asks_one_predicate_and_returns_its_probability() {
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(path("/decisions"))
        .and(header("authorization", "Bearer k"))
        .and(body_partial_json(json!({
            "model": "judge-test",
            "input": "open my email and",
            "questions": [{"type": "predicate", "instructions": "Finished?"}],
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "model": "judge-test",
            "answers": [{"type": "predicate", "name": "answer", "probability": 0.12}],
            "usage": {"input_tokens": 40, "output_tokens": 0},
        })))
        .expect(1)
        .mount(&server)
        .await;
    let judge = Decisions::new("k".into(), "judge-test".into(), Some(server.uri()));
    let p = judge
        .probability("open my email and", "Finished?")
        .await
        .unwrap();
    assert!((p - 0.12).abs() < 1e-6);
}
