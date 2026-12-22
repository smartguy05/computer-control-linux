//! "Done, or just thinking?": when the user pauses, a quick check on the words so
//! far decides whether to submit them or keep listening (OpenAI's Decisions API).
//!
//! The wait is graded ([`wait`]): a confident "finished" is sent at once, a
//! doubtful one waits a short while for him to go on (longer the more
//! doubtful), a low one the full thinking pause. Words that plainly trail on
//! ("…and", "…the", "um") are unfinished without asking ([`trails_on`]);
//! nothing is ever taken as finished locally.

use cc_core::traits::Judge;
use std::time::Duration;

pub const QUESTION: &str = "This is what a person has said so far to a voice assistant \
(transcribed speech), after which they went quiet. True if it is a complete request, \
question or answer that could be acted on as it is. False if they stopped mid-sentence or \
mid-thought: it ends on a word such as \"and\", \"so\", \"but\", \"the\", \"um\" or \"like\", \
announces more to come (\"first\", \"here's the thing\"), or trails off unfinished.";

/// The graded wait's short end: just under the bar to send at once.
pub const SHORTEST_WAIT: Duration = Duration::from_millis(700);

/// The graded wait's long end: just above the bar for the full thinking pause.
pub const LONGEST_SHORT_WAIT: Duration = Duration::from_millis(1500);

/// Longest the check may take; then the words are taken as finished.
pub const TIMEOUT: Duration = Duration::from_millis(2000);

/// The two bars of the graded wait (`voice.turn_send_at`, `voice.turn_wait_below`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bars {
    /// At or above: finished, sent at once.
    pub send_at: f32,
    /// Below: unfinished, the full thinking pause.
    pub wait_below: f32,
}

impl Bars {
    /// Both kept within 0..=1, and `wait_below` never above `send_at`.
    pub fn new(send_at: f32, wait_below: f32) -> Self {
        let unit = |x: f32, or: f32| if x.is_nan() { or } else { x.clamp(0.0, 1.0) };
        let send_at = unit(send_at, 0.8);
        Self {
            send_at,
            wait_below: unit(wait_below, 0.5).min(send_at),
        }
    }

    /// The bars `cfg` sets.
    pub fn of(cfg: &cc_core::config::VoiceConfig) -> Self {
        Self::new(cfg.turn_send_at, cfg.turn_wait_below)
    }
}

/// How much longer to listen after a pause, given the check's chance that the
/// words are finished (`None`: no answer, an error or a timeout: finished, as
/// before). Zero: send now. Between the bars: from [`LONGEST_SHORT_WAIT`] just
/// above `wait_below` down to [`SHORTEST_WAIT`] just under `send_at`. Never
/// longer than `thinking` (the full pause, `voice.thinking_pause_ms`).
pub fn wait(score: Option<f32>, bars: Bars, thinking: Duration) -> Duration {
    let Some(p) = score.filter(|p| !p.is_nan()) else {
        return Duration::ZERO;
    };
    if p >= bars.send_at {
        return Duration::ZERO;
    }
    if p < bars.wait_below {
        return thinking;
    }
    // `send_at > wait_below` here: the range between them is not empty.
    let doubt = (bars.send_at - p) / (bars.send_at - bars.wait_below);
    let span = LONGEST_SHORT_WAIT - SHORTEST_WAIT;
    (SHORTEST_WAIT + span.mul_f32(doubt.clamp(0.0, 1.0))).min(thinking)
}

/// Words after which a sentence always goes on.
const LEADS_ON: [&str; 12] = [
    "and", "but", "or", "so", "because", "to", "the", "a", "an", "my", "um", "uh",
];

/// Whether `heard` plainly stops mid-sentence: it ends on a word that always
/// leads on ("and", "but", "or", "so", "because", "to", "the", "a", "an", "my",
/// "um", "uh") without a full stop, question or exclamation mark after it, or
/// on a comma, a dash or an ellipsis. Decided locally, so no check is asked
/// for; only ever "unfinished", never "finished".
pub fn trails_on(heard: &str) -> bool {
    let text = heard.trim_end();
    if text.ends_with("...") {
        return true;
    }
    match text.chars().last() {
        None => return false,
        Some(',' | '-' | '\u{2013}' | '\u{2014}' | '\u{2026}') => return true,
        Some(_) => {}
    }
    let last = text.rsplit(char::is_whitespace).next().unwrap_or_default();
    // A closing quote or bracket does not end the sentence; a stop does.
    let word = last.trim_end_matches(['"', '\'', ')', '\u{201d}', '\u{2019}']);
    if word.ends_with(['.', '?', '!']) {
        return false;
    }
    let word = word.trim_start_matches(|c: char| !c.is_alphanumeric());
    LEADS_ON.contains(&word.to_lowercase().as_str())
}

/// The check's chance that `heard` is finished, or `None` on an error, a
/// timeout or a refusal (then the words count as finished). Logged as a
/// number at INFO, the words only at DEBUG.
pub async fn score(judge: &dyn Judge, heard: &str, timeout: Duration) -> Option<f32> {
    match tokio::time::timeout(timeout, judge.probability(heard, QUESTION)).await {
        Ok(Ok(p)) => {
            // His words only at DEBUG; the number is enough at INFO.
            tracing::info!("turn check: {p:.2} finished");
            tracing::debug!("turn check: {p:.2} finished for {:?}", heard.trim());
            Some(p)
        }
        Ok(Err(e)) => {
            tracing::warn!("turn check failed ({e}); taking the command as finished");
            None
        }
        Err(_) => {
            tracing::warn!("turn check timed out; taking the command as finished");
            None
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

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn defaults() -> Bars {
        Bars::of(&cc_core::config::VoiceConfig::default())
    }

    #[test]
    fn a_confident_finish_adds_nothing() {
        let think = ms(4000);
        for p in [0.8, 0.85, 0.95, 1.0] {
            assert_eq!(wait(Some(p), defaults(), think), Duration::ZERO, "{p}");
        }
    }

    #[test]
    fn no_answer_is_finished_as_before() {
        assert_eq!(wait(None, defaults(), ms(4000)), Duration::ZERO);
        assert_eq!(wait(Some(f32::NAN), defaults(), ms(4000)), Duration::ZERO);
    }

    #[test]
    fn a_low_score_waits_the_full_thinking_pause() {
        for p in [0.0, 0.1, 0.3, 0.49] {
            assert_eq!(wait(Some(p), defaults(), ms(4000)), ms(4000), "{p}");
        }
    }

    #[test]
    fn the_weak_finishes_in_his_log_would_each_have_listened_briefly() {
        // 2026-12-22: 0.52, 0.69 and 0.73 were all taken as finished at once;
        // one of them cut him off.
        let think = ms(4000);
        let waits: Vec<Duration> = [0.52, 0.69, 0.73]
            .iter()
            .map(|p| wait(Some(*p), defaults(), think))
            .collect();
        for w in &waits {
            assert!(
                (SHORTEST_WAIT..=LONGEST_SHORT_WAIT).contains(w),
                "{waits:?}"
            );
        }
        // The more doubtful, the longer.
        assert!(waits[0] > waits[1] && waits[1] > waits[2], "{waits:?}");
    }

    #[test]
    fn the_short_wait_runs_from_the_long_end_to_the_short_end() {
        let think = ms(4000);
        let at = |p| wait(Some(p), defaults(), think);
        assert_eq!(at(0.5), LONGEST_SHORT_WAIT, "at the lower bar");
        let near_top = at(0.799);
        assert!(
            near_top >= SHORTEST_WAIT && near_top < ms(720),
            "{near_top:?}"
        );
        // Halfway between the bars, halfway between the ends.
        let mid = at(0.65);
        assert!(mid > ms(1050) && mid < ms(1150), "{mid:?}");
    }

    #[test]
    fn the_short_wait_is_never_longer_than_the_thinking_pause() {
        assert!(wait(Some(0.52), defaults(), ms(1000)) <= ms(1000));
        assert_eq!(wait(Some(0.1), defaults(), ms(1000)), ms(1000));
        assert_eq!(wait(Some(0.6), defaults(), Duration::ZERO), Duration::ZERO);
    }

    #[test]
    fn bars_are_kept_in_order_and_in_range() {
        let b = Bars::new(0.4, 0.6);
        assert!(b.wait_below <= b.send_at, "{b:?}");
        assert_eq!(wait(Some(0.45), b, ms(4000)), Duration::ZERO);
        assert_eq!(wait(Some(0.3), b, ms(4000)), ms(4000));
        let b = Bars::new(1.7, -0.2);
        assert!((0.0..=1.0).contains(&b.send_at) && (0.0..=1.0).contains(&b.wait_below));
        // Equal bars: no short wait, today's single threshold.
        let b = Bars::new(0.5, 0.5);
        assert_eq!(wait(Some(0.5), b, ms(4000)), Duration::ZERO);
        assert_eq!(wait(Some(0.49), b, ms(4000)), ms(4000));
    }

    #[test]
    fn the_bars_come_from_the_config() {
        let mut v = cc_core::config::VoiceConfig::default();
        assert_eq!(
            Bars::of(&v),
            Bars {
                send_at: 0.8,
                wait_below: 0.5
            }
        );
        v.turn_send_at = 0.9;
        v.turn_wait_below = 0.3;
        assert_eq!(
            Bars::of(&v),
            Bars {
                send_at: 0.9,
                wait_below: 0.3
            }
        );
    }

    #[test]
    fn words_that_lead_on_are_unfinished_without_asking() {
        for heard in [
            "open my email and",
            "Open my email and...",
            "Open my email and…",
            "search for flights to",
            "open the",
            "write a note to my",
            "find the cheapest one, but",
            "I want to see the weather because",
            "Search for cheap flights, um",
            "Search for cheap flights, uh",
            "Search for cheap flights,",
            "open the file -",
            "So",
        ] {
            assert!(trails_on(heard), "{heard:?}");
        }
    }

    #[test]
    fn finished_or_doubtful_words_are_left_to_the_check() {
        for heard in [
            "open my email",
            "Open my email.",
            "I think so.",
            "What is it for?",
            "What does it look like",
            "Open the one called Bread and Butter",
            "and.",
            "Is it a or b?",
            "",
            "   ",
        ] {
            assert!(!trails_on(heard), "{heard:?}");
        }
    }

    #[tokio::test]
    async fn the_score_is_the_judges_or_none() {
        let t = Duration::from_millis(50);
        assert_eq!(
            score(&Fixed(Some(Some(0.69))), "open my email", t).await,
            Some(0.69)
        );
        assert_eq!(score(&Fixed(None), "open my email", t).await, None);
        assert_eq!(score(&Fixed(Some(None)), "open my email", t).await, None);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn his_words_never_reach_the_log_at_info_through_the_score() {
        let logs = crate::testlog::Capture::start();
        let t = Duration::from_millis(50);
        score(
            &Fixed(Some(Some(0.6))),
            "call Bartholomew about the pills",
            t,
        )
        .await;
        score(&Fixed(None), "call Bartholomew and", t).await;
        logs.assert_never("Bartholomew");
        logs.assert_never("pills");
    }
}
