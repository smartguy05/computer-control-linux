//! Shared HTTP plumbing: one client, JSON POST (whole or streamed), readable errors, one retry.

pub use crate::sse::SseEvent;
use crate::sse::SseParser;
use cc_core::{CoreError, Result};
use serde_json::Value;
use std::sync::OnceLock;
use std::time::Duration;

/// Process-wide client (connection pooling keeps repeat steps fast).
pub fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(90))
            .connect_timeout(Duration::from_secs(10))
            .user_agent(cc_core::app::current().user_agent(env!("CARGO_PKG_VERSION")))
            .build()
            .expect("HTTP client")
    })
}

/// Longest [`warm`] waits.
pub const WARM_TIMEOUT: Duration = Duration::from_secs(5);

/// Open a pooled connection to `url`'s host ahead of a request (TCP and TLS),
/// so the request itself does not pay for it: a bare request with no key, no
/// body and nothing of the user's. Whatever the server answers is ignored, and
/// so is a failure; it gives up after [`WARM_TIMEOUT`].
pub async fn warm(url: &str) {
    let bare = url.split(['?', '#']).next().unwrap_or(url);
    let request = client().head(bare).timeout(WARM_TIMEOUT).send();
    match tokio::time::timeout(WARM_TIMEOUT, request).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => tracing::debug!("warming a connection failed: {e}"),
        Err(_) => tracing::debug!("warming a connection timed out"),
    }
}

/// POST `body` as JSON and return the parsed JSON reply.
/// Retries once on 429 / 5xx / connection errors.
pub async fn post_json(url: &str, headers: &[(&str, String)], body: &Value) -> Result<Value> {
    let text = send(url, headers, body)
        .await?
        .text()
        .await
        .map_err(|e| CoreError::Model(redact(&e.to_string())))?;
    serde_json::from_str(&text)
        .map_err(|e| CoreError::Model(format!("bad JSON from provider: {e}")))
}

/// POST `body` as JSON and hand each server-sent event of the reply to `on_event`
/// as it arrives. Retried like [`post_json`], but only until the reply starts:
/// what was already handed out cannot be taken back.
pub async fn post_sse(
    url: &str,
    headers: &[(&str, String)],
    body: &Value,
    on_event: &mut (dyn for<'e> FnMut(&'e SseEvent) -> Result<()> + Send),
) -> Result<()> {
    let mut resp = send(url, headers, body).await?;
    let mut parser = SseParser::default();
    loop {
        let chunk = resp
            .chunk()
            .await
            .map_err(|e| CoreError::Model(format!("reply cut off: {}", redact(&e.to_string()))))?;
        let Some(chunk) = chunk else { break };
        for event in parser.push(&chunk) {
            on_event(&event)?;
        }
    }
    if let Some(event) = parser.finish() {
        on_event(&event)?;
    }
    Ok(())
}

/// Send the request and return a successful response, retrying once on
/// 429 / 5xx / connection errors.
async fn send(url: &str, headers: &[(&str, String)], body: &Value) -> Result<reqwest::Response> {
    let mut last = String::new();
    for attempt in 0..2 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(800)).await;
        }
        let mut req = client().post(url).json(body);
        for (k, v) in headers {
            req = req.header(*k, v);
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                last = redact(&e.to_string());
                if e.is_connect() || e.is_timeout() {
                    continue;
                }
                break;
            }
        };
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        let text = resp.text().await.unwrap_or_default();
        last = format!("HTTP {status}: {}", error_message(&text));
        if !(status.as_u16() == 429 || status.is_server_error()) {
            break;
        }
    }
    Err(CoreError::Model(last))
}

/// Pull `error.message` out of a provider error body, else a short snippet.
pub(crate) fn error_message(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
        .unwrap_or_else(|| body.chars().take(300).collect())
}

/// Never echo query-string keys (Gemini accepts `?key=`) into logs or errors.
pub(crate) fn redact(text: &str) -> String {
    match text.find("key=") {
        Some(i) => {
            let end = text[i..]
                .find(['&', ' ', ')'])
                .map_or(text.len(), |j| i + j);
            format!("{}key=***{}", &text[..i], &text[end..])
        }
        None => text.to_string(),
    }
}

/// Note what a call used, to see what prompts cost and whether caching works.
pub fn log_tokens(model: &str, input: &Value, cached: &Value, output: &Value) {
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    if let Some(input) = input.as_u64() {
        tracing::info!(
            "tokens ({model}): {input} in, {} of them cached, {} out",
            n(cached),
            n(output)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_provider_error() {
        assert_eq!(
            error_message(r#"{"error":{"message":"bad key"}}"#),
            "bad key"
        );
        assert_eq!(error_message("oops"), "oops");
    }

    #[test]
    fn redacts_keys() {
        assert_eq!(
            redact("GET /x?key=abc123&y=1 failed"),
            "GET /x?key=***&y=1 failed"
        );
    }
}
