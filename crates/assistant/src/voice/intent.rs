//! "Was that said to me?": a quick model check on speech heard in the follow-up
//! window, so musing aloud ("hmm, I'll have to think about this") does nothing.

use cc_core::action::extract_json_object;
use cc_core::traits::{ChatModel, StepRequest};
use std::time::Duration;

const SYSTEM: &str = "You decide whether speech picked up by a voice assistant's microphone \
was meant for the assistant. The assistant just answered the user, and the microphone stayed \
open for a moment without the wake word. The user may ask a follow-up question, give a new \
command, answer the assistant, or say thanks: that is meant for the assistant. The user may \
also think aloud (\"hmm, I'll have to think about that\", \"okay\", \"interesting\"), talk to \
someone else in the room, or be overheard from a TV or call: that is not meant for the \
assistant. Reply with exactly one JSON object: {\"to_assistant\": true} or {\"to_assistant\": false}.";

/// The classifier request for `heard`, given the last exchange.
pub fn request(last_request: &str, last_reply: &str, heard: &str) -> StepRequest {
    let user = format!(
        "The user last asked: {last_request:?}\nThe assistant replied: {last_reply:?}\n\
         Then the microphone heard: {heard:?}\nWas that meant for the assistant?"
    );
    let mut r = StepRequest::text(SYSTEM, user);
    // Room for a reasoning model's hidden thinking: at 20 the reply came back empty
    // or as an error, and the check then let everything through.
    r.max_tokens = 300;
    r
}

/// The model's verdict, if it gave one.
pub fn parse(reply: &str) -> Option<bool> {
    let json = extract_json_object(reply)?;
    serde_json::from_str::<serde_json::Value>(json)
        .ok()?
        .get("to_assistant")?
        .as_bool()
}

/// Whether `heard` was meant for the assistant. Fails open (true) on an error,
/// timeout or unclear answer, so a real question is never dropped.
pub async fn addressed(
    model: &dyn ChatModel,
    last: &(String, String),
    heard: &str,
    timeout: Duration,
) -> bool {
    let req = request(&last.0, &last.1, heard);
    match tokio::time::timeout(timeout, model.complete(&req)).await {
        Ok(Ok(reply)) => parse(&reply).unwrap_or_else(|| {
            // The reply can quote what was overheard: its text only at DEBUG.
            tracing::warn!("follow-up check gave no verdict; accepting");
            tracing::debug!("follow-up check reply: {reply:?}");
            true
        }),
        Ok(Err(e)) => {
            tracing::warn!("follow-up check failed ({e}); accepting");
            true
        }
        Err(_) => {
            tracing::warn!("follow-up check timed out; accepting");
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::testing::MockModel;

    #[test]
    fn parses_verdicts() {
        assert_eq!(parse(r#"{"to_assistant": true}"#), Some(true));
        assert_eq!(parse(r#"{"to_assistant":false}"#), Some(false));
        assert_eq!(
            parse("Sure:\n```json\n{\"to_assistant\": false}\n```"),
            Some(false)
        );
        assert_eq!(parse("yes"), None);
        assert_eq!(parse(r#"{"other": 1}"#), None);
    }

    #[test]
    fn request_carries_the_exchange() {
        let r = request("what hard drive?", "Get the WD Red.", "hmm, let me think");
        assert!(r.user.contains("what hard drive?"));
        assert!(r.user.contains("Get the WD Red."));
        assert!(r.user.contains("hmm, let me think"));
        assert!(r.json);
        assert!(r.image.is_none());
    }

    fn last() -> (String, String) {
        ("q".into(), "a".into())
    }

    #[tokio::test]
    async fn follows_the_model_and_fails_open() {
        let t = Duration::from_secs(1);
        let m = MockModel::new([r#"{"to_assistant": false}"#]);
        assert!(!addressed(&m, &last(), "hmm", t).await);
        let m = MockModel::new([r#"{"to_assistant": true}"#]);
        assert!(addressed(&m, &last(), "and the cheaper one?", t).await);
        // Out of replies = an error: accept.
        let m = MockModel::new(Vec::<String>::new());
        assert!(addressed(&m, &last(), "and the cheaper one?", t).await);
        let m = MockModel::new(["no idea"]);
        assert!(addressed(&m, &last(), "x", t).await);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_reply_without_a_verdict_is_not_logged() {
        let logs = crate::testlog::Capture::start();
        let m = MockModel::new(["He said: tell Bartholomew the pills are in"]);
        let heard = "tell Bartholomew the pills are in";
        assert!(addressed(&m, &last(), heard, Duration::from_secs(1)).await);
        assert!(
            logs.lines().iter().any(|l| l.contains("no verdict")),
            "{:?}",
            logs.lines()
        );
        logs.assert_never("Bartholomew");
        logs.assert_never("pills");
    }
}
