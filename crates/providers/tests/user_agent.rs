//! Without a chosen app, requests still say `cclinux/<version>` as they always did.

use cc_core::traits::{ChatModel, StepRequest};
use cc_providers::anthropic::Anthropic;
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn the_default_user_agent_is_unchanged() {
    let server = MockServer::builder().start().await;
    let agent = format!("cclinux/{}", env!("CARGO_PKG_VERSION"));
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("user-agent", agent.as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"content":[{"type":"text","text":"{\"action\":\"done\",\"message\":\"hey\"}"}]}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let m = Anthropic::new("k".into(), "claude-test".into(), Some(server.uri()));
    let reply = m
        .complete(&StepRequest::text("system text", "User request: hi"))
        .await
        .unwrap();
    assert!(reply.contains("hey"));
}
