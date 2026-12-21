//! The GitHub issue tracker against a local mock server (never the real API):
//! each call's method, path, headers and body, label creation and its refusal,
//! duplicates, screenshots, every failure kind, and that the token never
//! appears in an error.

use cc_core::CoreError;
use cc_core::traits::{IssueTracker, NewIssue, SendFailure};
use cc_providers::github::{API_VERSION, GitHub};
use serde_json::{Value, json};
use wiremock::matchers::{body_partial_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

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
        labels: vec![
            "reporter: Grandpa".into(),
            "auto-report".into(),
            "v0.1.0".into(),
        ],
    }
}

fn created(number: u64) -> ResponseTemplate {
    ResponseTemplate::new(201).set_body_json(json!({
        "number": number,
        "title": "[Grandpa] keeps failing: open my email",
        "labels": [],
        "created_at": "2026-12-21T10:00:00Z",
        "html_url": format!("https://github.com/helper/reports/issues/{number}"),
    }))
}

/// Labels: created, or already there (422).
async fn labels_ok(server: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/repos/helper/reports/labels"))
        .and(body_partial_json(json!({"name": "reporter: Grandpa"})))
        .respond_with(
            ResponseTemplate::new(201).set_body_json(json!({"name": "reporter: Grandpa"})),
        )
        .mount(server)
        .await;
    Mock::given(method("POST"))
        .and(path("/repos/helper/reports/labels"))
        .respond_with(ResponseTemplate::new(422).set_body_json(json!({
            "message": "Validation Failed",
            "errors": [{"resource": "Label", "code": "already_exists", "field": "name"}],
        })))
        .mount(server)
        .await;
}

fn failure(e: &CoreError) -> SendFailure {
    match e {
        CoreError::Tracker(why, _) => *why,
        other => panic!("not a tracker error: {other:?}"),
    }
}

/// The requests the server got to `path`.
async fn bodies(server: &MockServer, method_name: &str, p: &str) -> Vec<Value> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r: &&Request| r.method.as_str() == method_name && r.url.path() == p)
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect()
}

#[tokio::test]
async fn filing_an_issue_sends_the_documented_headers_and_labels() {
    let server = MockServer::start().await;
    labels_ok(&server).await;
    let agent = format!("cclinux/{}", env!("CARGO_PKG_VERSION"));
    Mock::given(method("POST"))
        .and(path("/repos/helper/reports/issues"))
        .and(header("accept", "application/vnd.github+json"))
        .and(header("x-github-api-version", API_VERSION))
        .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
        .and(header("user-agent", agent.as_str()))
        .and(body_partial_json(json!({
            "title": "[Grandpa] keeps failing: open my email",
            "body": "It went wrong twice.",
            "labels": ["reporter: Grandpa", "auto-report", "v0.1.0"],
        })))
        .respond_with(created(7))
        .expect(1)
        .mount(&server)
        .await;
    let filed = github(&server).file(&issue()).await.unwrap();
    assert_eq!(filed.number, 7);
    assert_eq!(filed.url, "https://github.com/helper/reports/issues/7");
    let made: Vec<String> = bodies(&server, "POST", "/repos/helper/reports/labels")
        .await
        .iter()
        .map(|b| b["name"].as_str().unwrap().to_string())
        .collect();
    for label in &issue().labels {
        assert!(made.contains(label), "{label} created: {made:?}");
    }
    assert_eq!(API_VERSION, "2022-11-28");
}

#[tokio::test]
async fn when_labels_cannot_be_created_the_issue_is_filed_without_them() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/repos/helper/reports/labels"))
        .respond_with(
            ResponseTemplate::new(403).set_body_json(
                json!({"message": "Resource not accessible by personal access token"}),
            ),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/repos/helper/reports/issues"))
        .respond_with(created(8))
        .expect(1)
        .mount(&server)
        .await;
    let filed = github(&server).file(&issue()).await.unwrap();
    assert_eq!(filed.number, 8);
    let sent = bodies(&server, "POST", "/repos/helper/reports/issues").await;
    let labels = sent[0].get("labels").and_then(Value::as_array);
    assert!(
        labels.is_none_or(|l| l.is_empty()),
        "no labels: {}",
        sent[0]
    );
    assert_eq!(
        sent[0]["title"],
        issue().title,
        "the name is still in the title"
    );
}

#[tokio::test]
async fn open_issues_are_found_by_labels_and_pull_requests_skipped() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/repos/helper/reports/issues"))
        .and(query_param("labels", "reporter: Grandpa,auto-report"))
        .and(query_param("state", "open"))
        .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "number": 5,
                "title": "[Grandpa] keeps failing: open my email",
                "labels": [{"name": "reporter: Grandpa"}, {"name": "auto-report"}],
                "created_at": "2026-12-19T08:30:00Z",
                "html_url": "https://github.com/helper/reports/issues/5"
            },
            {
                "number": 6,
                "title": "a pull request",
                "labels": [{"name": "auto-report"}],
                "created_at": "2026-12-20T08:30:00Z",
                "html_url": "https://github.com/helper/reports/pull/6",
                "pull_request": {"url": "x"}
            }
        ])))
        .expect(1)
        .mount(&server)
        .await;
    let labels = vec!["reporter: Grandpa".to_string(), "auto-report".to_string()];
    let open = github(&server).find_open(&labels).await.unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].number, 5);
    assert_eq!(open[0].labels, labels);
    assert_eq!(
        open[0].created,
        "2026-12-19T08:30:00Z".parse::<jiff::Timestamp>().unwrap()
    );
}

#[tokio::test]
async fn a_comment_goes_on_the_issue() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/repos/helper/reports/issues/5/comments"))
        .and(header("accept", "application/vnd.github+json"))
        .and(header("x-github-api-version", API_VERSION))
        .and(body_partial_json(json!({"body": "It happened again."})))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"id": 1})))
        .expect(1)
        .mount(&server)
        .await;
    github(&server)
        .comment(5, "It happened again.")
        .await
        .unwrap();
}

#[tokio::test]
async fn a_screenshot_is_committed_to_the_files_repository() {
    let server = MockServer::start().await;
    let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];
    Mock::given(method("PUT"))
        .and(path("/repos/helper/report-files/contents/reports/2026-12-21/r-9.jpg"))
        .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
        .and(header("x-github-api-version", API_VERSION))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "content": {
                "html_url": "https://github.com/helper/report-files/blob/main/reports/2026-12-21/r-9.jpg",
                "download_url": "https://raw.githubusercontent.com/helper/report-files/main/reports/2026-12-21/r-9.jpg"
            }
        })))
        .expect(1)
        .mount(&server)
        .await;
    let link = github(&server)
        .attach("reports/2026-12-21/r-9.jpg", &jpeg)
        .await
        .unwrap();
    assert_eq!(
        link,
        "https://github.com/helper/report-files/blob/main/reports/2026-12-21/r-9.jpg"
    );
    let sent = bodies(
        &server,
        "PUT",
        "/repos/helper/report-files/contents/reports/2026-12-21/r-9.jpg",
    )
    .await;
    let content = sent[0]["content"].as_str().unwrap().replace('\n', "");
    use base64::Engine;
    assert_eq!(
        base64::engine::general_purpose::STANDARD
            .decode(content)
            .unwrap(),
        jpeg
    );
    assert!(sent[0]["message"].as_str().is_some_and(|m| !m.is_empty()));
}

#[tokio::test]
async fn without_a_files_repository_nothing_is_uploaded() {
    let server = MockServer::start().await;
    let g = GitHub::new(TOKEN.into(), "helper/reports", "", Some(server.uri())).unwrap();
    let e = g.attach("reports/x.jpg", &[1]).await.unwrap_err();
    assert_eq!(failure(&e), SendFailure::NotSetUp);
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_repository_that_is_not_owner_and_name_is_refused() {
    for bad in ["", "reports", "a/b/c"] {
        let e = GitHub::new(TOKEN.into(), bad, "", None).unwrap_err();
        assert!(matches!(e, CoreError::Config(_)), "{bad:?}: {e:?}");
        assert!(!e.to_string().contains(TOKEN));
    }
}

/// Every call fails with `status` (and `headers`): the failure kind each gives.
async fn kind_of(status: u16, headers: &[(&str, &str)]) -> SendFailure {
    let server = MockServer::start().await;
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
async fn a_refused_report_is_rejected() {
    let server = MockServer::start().await;
    labels_ok(&server).await;
    Mock::given(method("POST"))
        .and(path("/repos/helper/reports/issues"))
        .respond_with(
            ResponseTemplate::new(422).set_body_json(json!({"message": "Validation Failed"})),
        )
        .mount(&server)
        .await;
    let e = github(&server).file(&issue()).await.unwrap_err();
    assert_eq!(failure(&e), SendFailure::Rejected);
}

#[tokio::test]
async fn no_connection_is_unreachable_and_never_shows_the_token() {
    // A port nothing listens on: bind one, note it, close it. (A dropped
    // `MockServer` goes back to wiremock's pool and keeps listening.)
    let uri = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    };
    let g = GitHub::new(
        TOKEN.into(),
        "helper/reports",
        "helper/report-files",
        Some(uri),
    )
    .unwrap();
    let e = g.file(&issue()).await.unwrap_err();
    assert_eq!(failure(&e), SendFailure::Unreachable);
    assert!(!format!("{e} {e:?}").contains(TOKEN));
}

#[tokio::test]
async fn debug_never_shows_the_token() {
    let server = MockServer::start().await;
    let text = format!("{:?}", github(&server));
    assert!(!text.contains(TOKEN), "{text}");
}

#[tokio::test]
async fn a_picture_already_stored_by_an_earlier_try_is_linked() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path(
            "/repos/helper/report-files/contents/reports/2026-12-21/r-9.jpg",
        ))
        .respond_with(ResponseTemplate::new(422).set_body_json(json!({
            "message": "Invalid request.\n\n\"sha\" wasn't supplied."
        })))
        .mount(&server)
        .await;
    let link = github(&server)
        .attach("reports/2026-12-21/r-9.jpg", &[1])
        .await
        .unwrap();
    assert!(
        link.ends_with("helper/report-files/blob/HEAD/reports/2026-12-21/r-9.jpg"),
        "{link}"
    );
    let e = github(&server).attach("../x.jpg", &[1]).await.unwrap_err();
    assert_eq!(
        failure(&e),
        SendFailure::Rejected,
        "no paths outside reports/"
    );
}
