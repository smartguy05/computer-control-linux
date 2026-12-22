//! The graded wait in `Voice::hear`: a confident "finished" is sent at once, a
//! doubtful one listens a short while (and joins what he says in it), a low
//! one the full thinking pause; words that trail on wait without asking the
//! check; the wait is timed as `extra wait`. No device: the microphone is a
//! channel, the check and speech to text are fakes.

use super::*;
use cc_core::config::{Config, VoiceMode};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

fn voice(change: impl FnOnce(&mut Config)) -> Arc<Voice> {
    let mut cfg = Config::default();
    cfg.voice.mode = VoiceMode::Pipeline;
    cfg.voice.wake = true;
    cfg.voice.output_device = "no such speaker (test)".into();
    cfg.voice.thinking_pause_ms = 4000;
    change(&mut cfg);
    Voice::new(
        &cfg,
        async_channel::unbounded().0,
        Arc::new(crate::NoSecrets),
    )
}

/// Says each line in turn (the last one again after that).
struct Script(Mutex<Vec<&'static str>>);

fn script(lines: &[&'static str]) -> Arc<Script> {
    let mut l = lines.to_vec();
    l.reverse();
    Arc::new(Script(Mutex::new(l)))
}

#[async_trait::async_trait]
impl cc_core::traits::SpeechToText for Script {
    async fn transcribe(&self, _: &AudioClip) -> cc_core::Result<String> {
        let mut l = self.0.lock().unwrap();
        let line = if l.len() > 1 { l.pop().unwrap() } else { l[0] };
        Ok(line.to_string())
    }
}

/// Always answers `p`, counting the times it was asked.
struct Judged {
    p: f32,
    asked: AtomicUsize,
}

#[async_trait::async_trait]
impl cc_core::traits::Judge for Judged {
    async fn probability(&self, _: &str, _: &str) -> cc_core::Result<f32> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Ok(self.p)
    }
}

fn loud() -> Vec<i16> {
    (0..320)
        .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
        .collect()
}

/// A second of speech after `delay_ms` (none: never), then quiet; the
/// microphone stays open.
fn rest_after(delay_ms: Option<u64>) -> tokio::sync::mpsc::UnboundedReceiver<Vec<i16>> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        if let Some(d) = delay_ms {
            tokio::time::sleep(Duration::from_millis(d)).await;
            for _ in 0..50 {
                let _ = tx.send(loud());
            }
            for chunk in vec![vec![0; 320]; 100] {
                let _ = tx.send(chunk);
            }
        }
        tokio::time::sleep(Duration::from_secs(10)).await;
    });
    rx
}

fn command() -> AudioClip {
    AudioClip {
        samples: loud().repeat(50),
        sample_rate: 16_000,
    }
}

/// `hear` with the check answering `p` and speech to text saying `lines`:
/// what was heard, how long it took and how often the check was asked.
async fn heard(
    p: f32,
    lines: &[&'static str],
    delay_ms: Option<u64>,
) -> (String, Duration, usize, Arc<Voice>) {
    let mut v = voice(|_| {});
    let judge = Arc::new(Judged {
        p,
        asked: AtomicUsize::new(0),
    });
    {
        let me = Arc::get_mut(&mut v).unwrap();
        me.stt = script(lines);
        me.judge = Some(judge.clone());
    }
    let mut rx = rest_after(delay_ms);
    let t0 = Instant::now();
    let text = v.hear(&mut rx, command()).await.unwrap();
    (text, t0.elapsed(), judge.asked.load(Ordering::SeqCst), v)
}

#[tokio::test]
async fn a_doubtful_finish_listens_briefly_and_joins_the_rest() {
    // 0.69: the owner's cut-off. He goes on 500 ms after the pause.
    let (text, _, _, _) = heard(
        0.69,
        &["call my doctor", "call my doctor at the clinic"],
        Some(500),
    )
    .await;
    assert_eq!(text, "call my doctor at the clinic");
}

#[tokio::test]
async fn a_doubtful_finish_with_nothing_more_ends_well_before_the_thinking_pause() {
    let (text, took, asked, _) = heard(0.69, &["open my email"], None).await;
    assert_eq!(text, "open my email");
    assert_eq!(asked, 1);
    // About a second (0.69 is doubtful), never the 4 s thinking pause.
    assert!(took >= Duration::from_millis(800), "{took:?}");
    assert!(took < Duration::from_millis(2000), "{took:?}");
}

#[tokio::test]
async fn a_confident_finish_is_sent_without_waiting() {
    let (text, took, _, _) = heard(0.95, &["open my email", "never heard"], Some(300)).await;
    assert_eq!(text, "open my email");
    assert!(took < Duration::from_millis(300), "{took:?}");
}

#[tokio::test]
async fn a_low_score_still_waits_for_the_rest() {
    let (text, _, _, _) = heard(
        0.1,
        &["open my email", "open my email in the other window"],
        Some(2500),
    )
    .await;
    assert_eq!(text, "open my email in the other window");
}

#[tokio::test]
async fn words_that_trail_on_wait_without_asking_the_check() {
    // The check would say finished (0.95); "…and" is unfinished locally, so the
    // rest is waited for, and only the joined words are checked.
    let (text, _, asked, _) = heard(
        0.95,
        &["open my email and", "open my email and the calendar"],
        Some(2500),
    )
    .await;
    assert_eq!(text, "open my email and the calendar");
    assert_eq!(asked, 1, "only the second round asks");
}

#[tokio::test]
async fn without_the_turn_check_a_trailing_word_is_sent_as_today() {
    let mut v = voice(|_| {});
    Arc::get_mut(&mut v).unwrap().stt = script(&["open my email and", "never heard"]);
    let mut rx = rest_after(Some(300));
    let text = v.hear(&mut rx, command()).await.unwrap();
    assert_eq!(text, "open my email and");
}

#[tokio::test]
async fn a_trailing_word_waits_even_without_a_judge() {
    // The eyes-free profile with no OpenAI key: `if_key`, no check to ask.
    // "…flights to" trails on, which needs no network to tell.
    let mut v = voice(|c| c.voice.turn_check = cc_core::config::TurnCheck::IfKey);
    assert!(v.judge.is_none());
    Arc::get_mut(&mut v).unwrap().stt =
        script(&["search for flights to", "search for flights to Denver"]);
    let mut rx = rest_after(Some(1500));
    let text = v.hear(&mut rx, command()).await.unwrap();
    assert_eq!(text, "search for flights to Denver");
}

#[tokio::test]
async fn without_a_judge_a_finished_command_is_sent_at_once() {
    let mut v = voice(|c| c.voice.turn_check = cc_core::config::TurnCheck::IfKey);
    Arc::get_mut(&mut v).unwrap().stt = script(&["what time is it", "never heard"]);
    let mut rx = rest_after(Some(300));
    let t0 = Instant::now();
    let text = v.hear(&mut rx, command()).await.unwrap();
    assert_eq!(text, "what time is it");
    assert!(
        t0.elapsed() < Duration::from_millis(300),
        "{:?}",
        t0.elapsed()
    );
}

#[tokio::test]
async fn the_graded_wait_is_timed_as_extra_wait() {
    let (_, _, _, v) = heard(0.69, &["open my email"], None).await;
    let clock = v.clock().clone();
    clock.submitted(Instant::now());
    clock.started(Instant::now());
    let t = clock.finished(Instant::now()).unwrap();
    let waited = t.extra_wait.expect("the short wait is timed");
    assert!(waited >= Duration::from_millis(800), "{t:?}");
    assert!(
        t.more_listening.unwrap() >= waited,
        "part of more listening: {t:?}"
    );
}

#[tokio::test]
async fn a_confident_finish_has_no_extra_wait() {
    let (_, _, _, v) = heard(0.95, &["open my email"], None).await;
    let clock = v.clock().clone();
    clock.submitted(Instant::now());
    clock.started(Instant::now());
    let t = clock.finished(Instant::now()).unwrap();
    assert_eq!(t.extra_wait, None, "{t:?}");
}
