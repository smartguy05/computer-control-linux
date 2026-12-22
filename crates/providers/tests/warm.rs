//! Warming connections ahead of a request (`http::warm`, `ChatModel::warm`):
//! the provider's host is reached once, with no key, no body and nothing of the
//! user's, and a dead host costs at most `WARM_TIMEOUT`. Local servers only.

use cc_core::traits::ChatModel;
use cc_providers::anthropic::Anthropic;
use cc_providers::http;
use cc_providers::openai::OpenAi;
use std::time::{Duration, Instant};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn server() -> MockServer {
    let server = MockServer::builder().start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    server
}

fn assert_bare(server_requests: &[wiremock::Request]) {
    assert_eq!(server_requests.len(), 1, "one request");
    let r = &server_requests[0];
    for header in ["x-api-key", "authorization", "x-goog-api-key"] {
        assert!(r.headers.get(header).is_none(), "{header} sent");
    }
    assert!(r.body.is_empty(), "a body was sent");
    assert!(r.url.query().is_none(), "a query was sent");
}

#[tokio::test]
async fn warm_reaches_the_host_once_with_nothing() {
    let s = server().await;
    http::warm(&format!("{}/v1/messages", s.uri())).await;
    assert_bare(&s.received_requests().await.unwrap());
}

#[tokio::test]
async fn a_dead_host_costs_at_most_the_warm_timeout() {
    assert!(http::WARM_TIMEOUT <= Duration::from_secs(5));
    let started = Instant::now();
    // A closed port: refused at once.
    http::warm("http://127.0.0.1:1/v1/messages").await;
    assert!(started.elapsed() < http::WARM_TIMEOUT + Duration::from_secs(1));
}

#[tokio::test]
async fn the_anthropic_model_warms_its_host() {
    let s = server().await;
    let m = Anthropic::new(
        "sk-ant-not-real".into(),
        "claude-test".into(),
        Some(s.uri()),
    );
    m.warm().await;
    assert_bare(&s.received_requests().await.unwrap());
}

#[tokio::test]
async fn the_openai_model_warms_its_host() {
    let s = server().await;
    let m = OpenAi::new("sk-not-real".into(), "gpt-test".into(), Some(s.uri()));
    m.warm().await;
    assert_bare(&s.received_requests().await.unwrap());
}
