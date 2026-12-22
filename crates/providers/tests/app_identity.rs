//! Requests and hints name the running app.
//!
//! Its own process, so choosing `ccwin` here leaves the other tests as `cclinux`.

use cc_core::app::{self, AppId};
use cc_core::config::{ModelConfig, ProviderKind};
use cc_core::traits::{ChatModel, StepRequest};
use cc_providers::anthropic::Anthropic;
use cc_providers::demo::DemoModel;
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn as_ccwin() {
    app::set(AppId {
        name: "ccwin",
        env_prefix: "CCWIN",
    })
    .unwrap();
}

#[test]
fn a_missing_key_names_the_apps_command() {
    as_ccwin();
    let config = ModelConfig {
        provider: ProviderKind::Anthropic,
        ..Default::default()
    };
    let err = cc_providers::chat_model(&config, None).err().unwrap();
    let text = err.to_string();
    assert!(text.contains("`ccwin key set anthropic`"), "{text}");
    assert!(!text.contains("cclinux"), "{text}");
}

#[tokio::test]
async fn the_demo_names_the_apps_command() {
    as_ccwin();
    let reply = DemoModel
        .complete(&StepRequest::text("system", "User request: hello there"))
        .await
        .unwrap();
    assert!(reply.contains("ccwin key set anthropic"), "{reply}");
    assert!(!reply.contains("cclinux"), "{reply}");
}

#[tokio::test]
async fn the_user_agent_names_the_app() {
    as_ccwin();
    let server = MockServer::builder().start().await;
    let agent = format!("ccwin/{}", env!("CARGO_PKG_VERSION"));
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
