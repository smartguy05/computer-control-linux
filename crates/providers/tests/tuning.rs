//! Speed settings on the wire: effort fields, and Anthropic's fast-mode fallback.

use cc_core::config::{Effort, Tuning};
use cc_core::traits::{ChatModel, StepRequest};
use cc_providers::{anthropic::Anthropic, gemini::Gemini};
use serde_json::json;
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn req() -> StepRequest {
    StepRequest::text("system text", "User request: hi")
}

fn reply() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"content":[{"type":"text","text":"ok"}]}))
}

#[tokio::test]
async fn anthropic_sends_effort_and_falls_back_from_fast_mode_once() {
    let server = MockServer::builder().start().await;
    // A model without fast mode refuses `speed`.
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(body_partial_json(json!({"speed":"fast"})))
        .respond_with(
            ResponseTemplate::new(400).set_body_json(
                json!({"error":{"message":"speed is not supported for this model"}}),
            ),
        )
        .with_priority(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(body_partial_json(json!({"output_config":{"effort":"low"}})))
        .respond_with(reply())
        .with_priority(2)
        .expect(2)
        .mount(&server)
        .await;
    let m =
        Anthropic::new("k".into(), "claude-test".into(), Some(server.uri())).with_tuning(Tuning {
            effort: Effort::Low,
            priority: true,
        });
    assert_eq!(m.complete(&req()).await.unwrap(), "ok");
    // The second request does not ask for fast mode again.
    assert_eq!(m.complete(&req()).await.unwrap(), "ok");
}

#[tokio::test]
async fn gemini_sends_the_thinking_level() {
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(path("/models/gem-test:generateContent"))
        .and(body_partial_json(
            json!({"generationConfig":{"thinkingConfig":{"thinkingLevel":"MINIMAL"}}}),
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"candidates":[{"content":{"parts":[{"text":"yo"}]}}]})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let m = Gemini::new("g".into(), "gem-test".into(), Some(server.uri())).with_tuning(Tuning {
        effort: Effort::Minimal,
        priority: false,
    });
    assert_eq!(m.complete(&req()).await.unwrap(), "yo");
}
