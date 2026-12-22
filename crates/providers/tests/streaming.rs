//! Streamed replies on the wire: each client asks for a stream and hands out the
//! reply in pieces as the server sends them.

use cc_core::config::{Effort, Tuning};
use cc_core::traits::{ChatModel, StepRequest};
use cc_providers::{anthropic::Anthropic, gemini::Gemini, openai::OpenAi};
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ANSWER: &str = r#"{"action":"done","message":"Hi there."}"#;

fn req() -> StepRequest {
    StepRequest::text("system text", "User request: hi")
}

/// An SSE body made of `events` (data lines), ending with `tail`.
fn sse(events: &[serde_json::Value], tail: &str) -> ResponseTemplate {
    let mut body: String = events.iter().map(|e| format!("data: {e}\n\n")).collect();
    body.push_str(tail);
    ResponseTemplate::new(200).set_body_raw(body, "text/event-stream")
}

/// The answer split in three, so the pieces are visible.
fn thirds() -> [&'static str; 3] {
    [&ANSWER[..10], &ANSWER[10..30], &ANSWER[30..]]
}

async fn collect(model: &dyn ChatModel) -> (String, Vec<String>) {
    let mut pieces = Vec::new();
    let whole = model
        .complete_streaming(&req(), &mut |p: &str| pieces.push(p.to_string()))
        .await
        .unwrap();
    (whole, pieces)
}

fn anthropic_events() -> Vec<serde_json::Value> {
    let mut events = vec![json!({"type":"message_start","message":{"usage":{"input_tokens":3}}})];
    events.extend(thirds().map(
        |t| json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}),
    ));
    events.push(json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":9}}));
    events.push(json!({"type":"message_stop"}));
    events
}

#[tokio::test]
async fn anthropic_streams() {
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("x-api-key", "k"))
        .and(body_partial_json(
            json!({"stream":true,"model":"claude-test"}),
        ))
        .respond_with(sse(&anthropic_events(), ""))
        .expect(1)
        .mount(&server)
        .await;
    let m = Anthropic::new("k".into(), "claude-test".into(), Some(server.uri()));
    let (whole, pieces) = collect(&m).await;
    assert_eq!(whole, ANSWER);
    assert_eq!(pieces, thirds());
}

#[tokio::test]
async fn anthropic_streaming_falls_back_from_fast_mode() {
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(body_partial_json(json!({"speed":"fast"})))
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_json(json!({"error":{"message":"speed is not supported"}})),
        )
        .with_priority(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(body_partial_json(json!({"stream":true})))
        .respond_with(sse(&anthropic_events(), ""))
        .with_priority(2)
        .expect(1)
        .mount(&server)
        .await;
    let m =
        Anthropic::new("k".into(), "claude-test".into(), Some(server.uri())).with_tuning(Tuning {
            effort: Effort::default(),
            priority: true,
        });
    assert_eq!(collect(&m).await.0, ANSWER);
}

#[tokio::test]
async fn openai_streams_and_asks_for_usage() {
    let server = MockServer::builder().start().await;
    let mut events: Vec<_> = thirds()
        .map(|t| json!({"choices":[{"index":0,"delta":{"content":t}}]}))
        .to_vec();
    events.push(json!({"choices":[],"usage":{"prompt_tokens":3,"completion_tokens":9}}));
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(header("authorization", "Bearer k"))
        .and(body_partial_json(
            json!({"stream":true,"stream_options":{"include_usage":true}}),
        ))
        .respond_with(sse(&events, "data: [DONE]\n\n"))
        .expect(1)
        .mount(&server)
        .await;
    // `official` comes from having no endpoint; point the official client at the mock.
    let m = OpenAi::new("k".into(), "gpt-test".into(), None).with_base(server.uri());
    let (whole, pieces) = collect(&m).await;
    assert_eq!(whole, ANSWER);
    assert_eq!(pieces, thirds());
}

#[tokio::test]
async fn openai_compatible_servers_stream_without_stream_options() {
    let server = MockServer::builder().start().await;
    let events: Vec<_> = thirds()
        .map(|t| json!({"choices":[{"delta":{"content":t}}]}))
        .to_vec();
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(body_partial_json(json!({"stream":true})))
        .respond_with(sse(&events, "data: [DONE]"))
        .expect(1)
        .mount(&server)
        .await;
    let m = OpenAi::new(
        String::new(),
        "llava".into(),
        Some(format!("{}/v1", server.uri())),
    );
    assert_eq!(collect(&m).await.0, ANSWER);
    let sent: serde_json::Value =
        serde_json::from_slice(&server.received_requests().await.unwrap()[0].body).unwrap();
    assert!(sent.get("stream_options").is_none());
}

#[tokio::test]
async fn gemini_streams() {
    let server = MockServer::builder().start().await;
    let events: Vec<_> = thirds()
        .map(|t| json!({"candidates":[{"content":{"parts":[{"text":t}]}}]}))
        .to_vec();
    Mock::given(method("POST"))
        .and(path("/models/gem-test:streamGenerateContent"))
        .and(query_param("alt", "sse"))
        .and(header("x-goog-api-key", "g"))
        .respond_with(sse(&events, ""))
        .expect(1)
        .mount(&server)
        .await;
    let m = Gemini::new("g".into(), "gem-test".into(), Some(server.uri()));
    let (whole, pieces) = collect(&m).await;
    assert_eq!(whole, ANSWER);
    assert_eq!(pieces, thirds());
}

#[tokio::test]
async fn an_error_before_the_stream_is_retried_once() {
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503).set_body_string("busy"))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(sse(&anthropic_events(), ""))
        .with_priority(2)
        .mount(&server)
        .await;
    let m = Anthropic::new("k".into(), "claude-test".into(), Some(server.uri()));
    assert_eq!(collect(&m).await.0, ANSWER);
}
