//! The GitHub issue tracker against a local mock server (never the real API):
//! nothing is sent to a repository that is not private, and every failure
//! status sorts into its kind with the token never in the error.

use cc_core::CoreError;
use cc_core::traits::{IssueTracker, NewIssue, SendFailure};
use cc_providers::github::GitHub;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TOKEN: &str = "github_pat_11ABCDEFG0123456789_SuperSecretTokenValue42";

fn github(server: &MockServer) -> GitHub {
    GitHub::new(
        TOKEN.into(),
        "helper/reports",
        "helper/report-files",
        Some(server.uri()),
    )
    .unwrap()
}

fn issue() -> NewIssue {
    NewIssue {
        title: "[Grandpa] keeps failing: open my email".into(),
        body: "It went wrong twice.".into(),
        labels: vec!["reporter: Grandpa".into(), "auto-report".into()],
    }
}

fn failure(e: &CoreError) -> SendFailure {
    match e {
        CoreError::Tracker(why, _) => *why,
        other => panic!("not a tracker error: {other:?}"),
    }
}

/// `helper/{repo}` answers with `private`.
async fn repo(server: &MockServer, repo: &str, private: bool) {
    Mock::given(method("GET"))
        .and(path(format!("/repos/helper/{repo}")))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"full_name": format!("helper/{repo}"), "private": private})),
        )
        .mount(server)
        .await;
}

/// Every other request succeeds (so only the privacy check can stop it).
async fn anything_else_works(server: &MockServer) {
    Mock::given(wiremock::matchers::any())
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "number": 7,
            "title": "x",
            "labels": [],
            "created_at": "2026-12-21T10:00:00Z",
            "html_url": "https://github.com/helper/reports/issues/7",
            "content": {"html_url": "https://github.com/helper/report-files/blob/main/x.jpg"},
        })))
        .mount(server)
        .await;
}

/// What reached the server other than the privacy checks.
async fn sent(server: &MockServer) -> Vec<String> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.method.as_str() != "GET" || r.url.path().contains("/issues"))
        .map(|r| format!("{} {}", r.method, r.url.path()))
        .collect()
}

#[tokio::test]
async fn nothing_goes_to_a_public_issues_repository() {
    let server = MockServer::builder().start().await;
    repo(&server, "reports", false).await;
    repo(&server, "report-files", true).await;
    anything_else_works(&server).await;
    let g = github(&server);
    for e in [
        g.file(&issue()).await.unwrap_err(),
        g.comment(5, "again").await.unwrap_err(),
        g.find_open(&["auto-report".to_string()]).await.unwrap_err(),
    ] {
        assert_eq!(failure(&e), SendFailure::NotSetUp, "{e}");
        assert!(e.to_string().contains("private"), "{e}");
        assert!(!e.to_string().contains(TOKEN));
    }
    assert!(sent(&server).await.is_empty(), "{:?}", sent(&server).await);
}

#[tokio::test]
async fn no_picture_goes_to_a_public_files_repository() {
    let server = MockServer::builder().start().await;
    repo(&server, "reports", true).await;
    repo(&server, "report-files", false).await;
    anything_else_works(&server).await;
    let g = github(&server);
    let e = g.attach("reports/x.jpg", &[1]).await.unwrap_err();
    assert_eq!(failure(&e), SendFailure::NotSetUp);
    assert!(sent(&server).await.is_empty(), "{:?}", sent(&server).await);
    // The issues repository is private: the text still goes.
    g.file(&issue()).await.unwrap();
}

#[tokio::test]
async fn a_repository_whose_privacy_is_not_known_is_not_used() {
    // No `private` field (an odd reply) is not private.
    let server = MockServer::builder().start().await;
    Mock::given(method("GET"))
        .and(path("/repos/helper/reports"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"full_name": "helper/reports"})),
        )
        .mount(&server)
        .await;
    anything_else_works(&server).await;
    let e = github(&server).file(&issue()).await.unwrap_err();
    assert_eq!(failure(&e), SendFailure::NotSetUp);
    assert!(sent(&server).await.is_empty());
}

#[tokio::test]
async fn a_private_repository_is_checked_once() {
    let server = MockServer::builder().start().await;
    repo(&server, "reports", true).await;
    anything_else_works(&server).await;
    let g = github(&server);
    g.file(&issue()).await.unwrap();
    g.comment(7, "again").await.unwrap();
    let checks = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.method.as_str() == "GET" && r.url.path() == "/repos/helper/reports")
        .count();
    assert_eq!(checks, 1, "the answer is kept");
}

/// Every call fails with `status` (and `headers`): the failure kind each gives.
async fn kind_of(status: u16, headers: &[(&str, &str)]) -> SendFailure {
    // A server of its own, not one from wiremock's pool: the shared HTTP
    // client could otherwise reuse a kept-alive connection to a pooled server
    // that was reset meanwhile and see no reply at all (Unreachable).
    let server = MockServer::builder().start().await;
    let mut response = ResponseTemplate::new(status)
        .set_body_json(json!({"message": format!("Bad credentials for {TOKEN}")}));
    for (k, v) in headers {
        response = response.insert_header(*k, *v);
    }
    Mock::given(wiremock::matchers::any())
        .respond_with(response)
        .mount(&server)
        .await;
    let g = github(&server);
    let errors = [
        g.file(&issue()).await.unwrap_err(),
        g.find_open(&["auto-report".to_string()]).await.unwrap_err(),
        g.comment(5, "again").await.unwrap_err(),
        g.attach("reports/x.jpg", &[1]).await.unwrap_err(),
    ];
    let kinds: Vec<SendFailure> = errors.iter().map(failure).collect();
    for e in &errors {
        let text = format!("{e} {e:?}");
        assert!(!text.contains(TOKEN), "the token leaked: {text}");
        assert!(
            !text.contains("SuperSecret"),
            "part of the token leaked: {text}"
        );
    }
    assert!(kinds.iter().all(|k| *k == kinds[0]), "{status}: {kinds:?}");
    kinds[0]
}

#[tokio::test]
async fn a_bad_token_or_repository_is_not_set_up() {
    assert_eq!(kind_of(401, &[]).await, SendFailure::NotSetUp);
    assert_eq!(kind_of(404, &[]).await, SendFailure::NotSetUp);
    assert_eq!(
        kind_of(403, &[("x-ratelimit-remaining", "12")]).await,
        SendFailure::NotSetUp
    );
}

#[tokio::test]
async fn server_errors_and_rate_limits_are_busy() {
    assert_eq!(kind_of(500, &[]).await, SendFailure::Busy);
    assert_eq!(kind_of(502, &[]).await, SendFailure::Busy);
    assert_eq!(
        kind_of(429, &[("retry-after", "60")]).await,
        SendFailure::Busy
    );
    assert_eq!(
        kind_of(403, &[("x-ratelimit-remaining", "0")]).await,
        SendFailure::Busy
    );
}

#[tokio::test]
async fn a_secondary_rate_limit_is_busy() {
    assert_eq!(
        kind_of(
            403,
            &[("retry-after", "60"), ("x-ratelimit-remaining", "40")]
        )
        .await,
        SendFailure::Busy
    );
}
