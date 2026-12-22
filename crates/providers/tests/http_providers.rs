//! Wire-level tests: each client talks to a local mock server.

use cc_core::traits::{ChatModel, StepRequest};
use cc_providers::{anthropic::Anthropic, gemini::Gemini, openai::OpenAi};
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn req() -> StepRequest {
    StepRequest::text("system text", "User request: hi")
}

#[tokio::test]
async fn anthropic_round_trip() {
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("x-api-key", "k"))
        .and(header("anthropic-version", "2023-06-01"))
        .and(body_partial_json(
            json!({"model":"claude-test","system":[{"type":"text","text":"system text","cache_control":{"type":"ephemeral"}}]}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"content":[{"type":"text","text":"{\"action\":\"done\",\"message\":\"hey\"}"}]}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let m = Anthropic::new("k".into(), "claude-test".into(), Some(server.uri()));
    assert!(m.complete(&req()).await.unwrap().contains("hey"));
}

#[tokio::test]
async fn openai_compatible_round_trip_without_key() {
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(body_partial_json(
            json!({"model":"llava","max_tokens":1024}),
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"choices":[{"message":{"content":"ok"}}]})),
        )
        .mount(&server)
        .await;
    let m = OpenAi::new(
        String::new(),
        "llava".into(),
        Some(format!("{}/v1", server.uri())),
    );
    assert_eq!(m.complete(&req()).await.unwrap(), "ok");
}

#[tokio::test]
async fn gemini_round_trip_uses_header_key() {
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(path("/models/gem-test:generateContent"))
        .and(header("x-goog-api-key", "g"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"candidates":[{"content":{"parts":[{"text":"yo"}]}}]})),
        )
        .mount(&server)
        .await;
    let m = Gemini::new("g".into(), "gem-test".into(), Some(server.uri()));
    assert_eq!(m.complete(&req()).await.unwrap(), "yo");
}

#[tokio::test]
async fn errors_are_readable_and_5xx_retried() {
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(503).set_body_json(json!({"error":{"message":"overloaded"}})),
        )
        .expect(2)
        .mount(&server)
        .await;
    let m = Anthropic::new("k".into(), "c".into(), Some(server.uri()));
    let err = m.complete(&req()).await.unwrap_err().to_string();
    assert!(err.contains("503") && err.contains("overloaded"), "{err}");

    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(401).set_body_json(json!({"error":{"message":"bad key"}})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let m = Gemini::new("g".into(), "x".into(), Some(server.uri()));
    assert!(
        m.complete(&req())
            .await
            .unwrap_err()
            .to_string()
            .contains("bad key")
    );
}

#[tokio::test]
async fn web_search_round_trip() {
    use cc_core::traits::Tool;
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(path("/v1/responses"))
        .and(header("authorization", "Bearer k"))
        .and(body_partial_json(
            json!({"model":"m","tools":[{"type":"web_search"}],"input":"weather in Chicago"}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"output":[
            {"type":"message","content":[{"type":"output_text","text":"Cloudy, 41°F.",
              "annotations":[{"type":"url_citation","url":"https://w.example","title":"W"}]}]}]})))
        .expect(1)
        .mount(&server)
        .await;
    let t = cc_providers::openai::WebSearch::new(
        "k".into(),
        "m".into(),
        Some(format!("{}/v1", server.uri())),
    );
    let out = t.run(json!({"query":"weather in Chicago"})).await.unwrap();
    assert!(out.message.starts_with("Cloudy, 41°F."));
    assert!(out.message.contains("https://w.example"));
    assert!(t.run(json!({})).await.is_err());
}

#[tokio::test]
async fn generate_image_round_trip_openai() {
    use cc_core::traits::Tool;
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(path("/v1/images/generations"))
        .and(header("authorization", "Bearer k"))
        .and(body_partial_json(
            json!({"model":"img","prompt":"a red fox","size":"1536x1024"}),
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data":[{"b64_json":"aGVsbG8="}],"output_format":"png"})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let dir = std::env::temp_dir().join(format!("cclinux-img-test-{}", std::process::id()));
    let t = cc_providers::image::ImageTool::new(
        cc_core::config::ProviderKind::OpenAi,
        "k".into(),
        "img".into(),
        Some(format!("{}/v1", server.uri())),
        dir.clone(),
    )
    .unwrap();
    let out = t
        .run(json!({"prompt":"a red fox","title":"Red fox","shape":"wide"}))
        .await
        .unwrap();
    assert_eq!(out.files.len(), 1);
    let file = &out.files[0];
    assert!(file.starts_with(&dir) && file.extension().unwrap() == "png");
    assert!(
        file.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("red-fox-")
    );
    assert_eq!(std::fs::read(file).unwrap(), b"hello");
    assert!(out.message.contains("shown on screen"));
    assert!(t.run(json!({})).await.is_err());
    assert!(t.run(json!({"prompt":"x".repeat(2001)})).await.is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn generate_image_round_trip_gemini_and_errors() {
    use cc_core::traits::Tool;
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(path("/v1beta/models/img:generateContent"))
        .and(header("x-goog-api-key", "k"))
        .and(body_partial_json(json!({"contents":[{"parts":[{"text":"a fox"}]}],
            "generationConfig":{"imageConfig":{"aspectRatio":"1:1"}}})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"candidates":[{"content":
            {"parts":[{"text":"Here"},{"inlineData":{"mimeType":"image/jpeg","data":"aGVsbG8="}}]}}]})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1beta/models/refuses:generateContent"))
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_json(json!({"error":{"message":"This prompt is not allowed."}})),
        )
        .mount(&server)
        .await;
    let dir = std::env::temp_dir().join(format!("cclinux-img-test-g-{}", std::process::id()));
    let tool = |model: &str| {
        cc_providers::image::ImageTool::new(
            cc_core::config::ProviderKind::Gemini,
            "k".into(),
            model.into(),
            Some(format!("{}/v1beta", server.uri())),
            dir.clone(),
        )
        .unwrap()
    };
    let out = tool("img").run(json!({"prompt":"a fox"})).await.unwrap();
    assert_eq!(out.files[0].extension().unwrap(), "jpg");
    assert_eq!(std::fs::read(&out.files[0]).unwrap(), b"hello");
    // The provider's reason reaches the model, never the key.
    let e = tool("refuses")
        .run(json!({"prompt":"a fox"}))
        .await
        .unwrap_err()
        .to_string();
    assert!(e.contains("not allowed") && !e.contains("\"k\""), "{e}");
    // Claude has no picture model.
    assert!(
        cc_providers::image::ImageTool::new(
            cc_core::config::ProviderKind::Anthropic,
            "k".into(),
            "m".into(),
            None,
            dir.clone()
        )
        .is_none()
    );
    let _ = std::fs::remove_dir_all(dir);
}
