//! "Done, or just thinking?": when the user pauses, a quick check on the words so
//! far decides whether to submit them or keep listening (OpenAI's Decisions API).

use cc_core::traits::Judge;
use std::time::Duration;

pub const QUESTION: &str = "This is what a person has said so far to a voice assistant \
(transcribed speech), after which they went quiet. True if it is a complete request, \
question or answer that could be acted on as it is. False if they stopped mid-sentence or \
mid-thought: it ends on a word such as \"and\", \"so\", \"but\", \"the\", \"um\" or \"like\", \
announces more to come (\"first\", \"here's the thing\"), or trails off unfinished.";

/// Below this chance of being finished, keep listening.
pub const THRESHOLD: f32 = 0.5;

/// Longest the check may take; then the words are taken as finished.
pub const TIMEOUT: Duration = Duration::from_millis(2000);

/// Whether `heard` sounds finished. True on an error, timeout or refusal, so a
/// failing check only falls back to the plain pause rule.
pub async fn finished(judge: &dyn Judge, heard: &str, timeout: Duration) -> bool {
    match tokio::time::timeout(timeout, judge.probability(heard, QUESTION)).await {
        Ok(Ok(p)) => {
            // His words only at DEBUG; the number is enough at INFO.
            tracing::info!("turn check: {p:.2} finished");
            tracing::debug!("turn check: {p:.2} finished for {:?}", heard.trim());
            p >= THRESHOLD
        }
        Ok(Err(e)) => {
            tracing::warn!("turn check failed ({e}); taking the command as finished");
            true
        }
        Err(_) => {
            tracing::warn!("turn check timed out; taking the command as finished");
            true
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use cc_core::{CoreError, Result};

    /// Always gives the same answer; `None` fails; `Some(None)` never answers.
    pub struct Fixed(pub Option<Option<f32>>);

    #[async_trait::async_trait]
    impl Judge for Fixed {
        async fn probability(&self, _: &str, question: &str) -> Result<f32> {
            assert_eq!(question, QUESTION);
            match self.0 {
                Some(Some(p)) => Ok(p),
                Some(None) => std::future::pending().await,
                None => Err(CoreError::Model("down".into())),
            }
        }
    }

    #[tokio::test]
    async fn follows_the_judge_and_fails_to_finished() {
        let t = Duration::from_millis(50);
        assert!(!finished(&Fixed(Some(Some(0.1))), "open my email and", t).await);
        assert!(finished(&Fixed(Some(Some(0.9))), "open my email", t).await);
        assert!(finished(&Fixed(None), "open my email and", t).await);
        assert!(finished(&Fixed(Some(None)), "open my email and", t).await);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn his_words_never_reach_the_log_at_info() {
        let logs = crate::testlog::Capture::start();
        let t = Duration::from_millis(50);
        finished(
            &Fixed(Some(Some(0.9))),
            "call Bartholomew about the pills",
            t,
        )
        .await;
        finished(&Fixed(Some(Some(0.1))), "call Bartholomew and", t).await;
        logs.assert_never("Bartholomew");
        logs.assert_never("pills");
    }
}
