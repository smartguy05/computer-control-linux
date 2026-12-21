//! One GitHub REST request: the documented headers, the token only in
//! `Authorization`, and failures sorted into [`SendFailure`]s with the token
//! taken out of every message.

use cc_core::traits::SendFailure;
use cc_core::{CoreError, Result};
use reqwest::{Method, StatusCode, header::HeaderMap};
use serde_json::Value;

/// A reply that was not a success: its status and GitHub's message.
pub(super) struct Refused {
    pub status: StatusCode,
    pub message: String,
    pub failure: SendFailure,
}

/// Send `body` (if any) with `method` to `url`. `Err(Ok(refused))` is a reply
/// with an error status; `Err(Err(e))` is no reply at all.
pub(super) async fn send(
    token: &str,
    method: Method,
    url: &str,
    body: Option<&Value>,
) -> std::result::Result<Value, std::result::Result<Refused, CoreError>> {
    let mut req = crate::http::client()
        .request(method, url)
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", super::API_VERSION)
        .bearer_auth(token);
    if let Some(body) = body {
        req = req.json(body);
    }
    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            let msg = hide(&e.to_string(), token);
            return Err(Err(CoreError::Tracker(
                SendFailure::Unreachable,
                format!("GitHub could not be reached: {msg}"),
            )));
        }
    };
    let status = resp.status();
    let headers = resp.headers().clone();
    let text = resp.text().await.unwrap_or_default();
    if status.is_success() {
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        return serde_json::from_str(&text).map_err(|e| {
            Err(CoreError::Tracker(
                SendFailure::Rejected,
                format!("GitHub sent a reply that is not JSON: {e}"),
            ))
        });
    }
    let message = hide(&message(&text), token);
    let failure = classify(status, &headers, &message);
    Err(Ok(Refused {
        status,
        message,
        failure,
    }))
}

/// What a failed status (with its headers and GitHub's `message`) means for
/// the outbox. A 403 is a rate limit, not a bad token, when the primary limit
/// is used up (`x-ratelimit-remaining: 0`), when GitHub says when to try again
/// (`retry-after`, the secondary limit) or when its message says so.
pub(super) fn classify(status: StatusCode, headers: &HeaderMap, message: &str) -> SendFailure {
    let remaining = headers
        .get("x-ratelimit-remaining")
        .and_then(|v| v.to_str().ok())
        .map(str::trim);
    let limited = remaining == Some("0")
        || headers.contains_key("retry-after")
        || message.to_ascii_lowercase().contains("rate limit");
    match status.as_u16() {
        429 => SendFailure::Busy,
        403 if limited => SendFailure::Busy,
        401 | 403 | 404 => SendFailure::NotSetUp,
        s if s >= 500 => SendFailure::Busy,
        _ => SendFailure::Rejected,
    }
}

/// The error for `refused`, when doing `what`.
pub(super) fn error(what: &str, refused: Refused) -> CoreError {
    CoreError::Tracker(
        refused.failure,
        format!(
            "GitHub refused to {what}: HTTP {}: {}",
            refused.status, refused.message
        ),
    )
}

/// `send`, with a refusal turned into its error.
pub(super) async fn call(
    token: &str,
    method: Method,
    url: &str,
    body: Option<&Value>,
    what: &str,
) -> Result<Value> {
    match send(token, method, url, body).await {
        Ok(v) => Ok(v),
        Err(Ok(refused)) => Err(error(what, refused)),
        Err(Err(e)) => Err(e),
    }
}

/// GitHub's `message`, else a short snippet of the body.
fn message(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["message"].as_str().map(str::to_string))
        .unwrap_or_else(|| body.chars().take(200).collect())
}

/// `text` with the token (and any other secret value) taken out.
pub(super) fn hide(text: &str, token: &str) -> String {
    let text = if token.is_empty() {
        text.to_string()
    } else {
        text.replace(token, "***")
    };
    cc_core::memory::guard::redact(&text)
}

/// `text` percent-encoded for a URL query value.
pub(super) fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_sort_into_failures() {
        let none = HeaderMap::new();
        let mut empty = HeaderMap::new();
        empty.insert("x-ratelimit-remaining", "0".parse().unwrap());
        let s = |n| StatusCode::from_u16(n).unwrap();
        let bad = "Bad credentials";
        assert_eq!(classify(s(401), &none, bad), SendFailure::NotSetUp);
        assert_eq!(classify(s(403), &none, bad), SendFailure::NotSetUp);
        assert_eq!(classify(s(403), &empty, bad), SendFailure::Busy);
        assert_eq!(classify(s(404), &none, "Not Found"), SendFailure::NotSetUp);
        assert_eq!(classify(s(422), &none, ""), SendFailure::Rejected);
        assert_eq!(classify(s(429), &none, ""), SendFailure::Busy);
        assert_eq!(classify(s(503), &none, ""), SendFailure::Busy);
    }

    #[test]
    fn a_secondary_rate_limit_is_busy_not_a_bad_token() {
        let s = StatusCode::FORBIDDEN;
        let mut later = HeaderMap::new();
        later.insert("retry-after", "60".parse().unwrap());
        assert_eq!(classify(s, &later, "Forbidden"), SendFailure::Busy);
        let msg = "You have exceeded a secondary rate limit. Please wait a few minutes.";
        assert_eq!(classify(s, &HeaderMap::new(), msg), SendFailure::Busy);
        assert_eq!(
            classify(s, &HeaderMap::new(), "API rate limit exceeded for user"),
            SendFailure::Busy
        );
        assert_eq!(
            classify(
                s,
                &HeaderMap::new(),
                "Resource not accessible by personal access token"
            ),
            SendFailure::NotSetUp
        );
    }

    #[test]
    fn the_token_is_hidden_and_values_encoded() {
        assert_eq!(hide("bad tok-123 here", "tok-123"), "bad *** here");
        assert_eq!(
            encode("reporter: Grandpa,auto"),
            "reporter%3A%20Grandpa%2Cauto"
        );
    }
}
