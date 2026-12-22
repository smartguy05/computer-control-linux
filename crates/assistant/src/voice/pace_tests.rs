//! His learnt pace (`pace.rs`) and how the voice uses it: only with
//! `voice.adapt_pauses`, within `silence_ms..=2 s`, numbers only.
//!
//! Nothing here writes a file: a `Voice` keeps its `Pace` in memory, and only
//! the session gives it a store (`pace.json` in the data folder).

use super::*;
use crate::voice::Voice;
use cc_core::config::{Config, VoiceMode};
use std::sync::Arc;

fn with(pauses: &[u32]) -> Pace {
    let mut p = Pace::default();
    for ms in pauses {
        p.heard(*ms);
    }
    p
}

#[test]
fn nothing_known_is_the_configured_silence() {
    assert_eq!(Pace::default().silence_ms(900), 900);
    // Too few to go by.
    assert_eq!(with(&[1500; ENOUGH - 1]).silence_ms(900), 900);
}

#[test]
fn longer_pauses_lengthen_it() {
    let s = with(&[1200; 10]).silence_ms(900);
    assert!((1200 + MARGIN_MS..=LONGEST).contains(&s), "{s}");
}

#[test]
fn never_above_about_two_seconds() {
    assert_eq!(with(&[1990; 20]).silence_ms(900), LONGEST);
}

#[test]
fn thinking_pauses_no_silence_could_bridge_are_not_learnt() {
    // He went on 2.5-3 s after a pause, in the graded wait: that is what the
    // wait and the carry-on are for. Learnt, they would make every command
    // wait 2 s.
    let mut pauses = vec![600; 8];
    pauses.extend([2500, 3000]);
    let p = with(&pauses);
    assert_eq!(p.len(), 8);
    assert_eq!(p.silence_ms(900), 900);
    // Nor from a file kept before they were left out.
    let kept: Pace =
        serde_json::from_str(r#"{"pauses":[600,600,600,600,600,600,600,600,2500,3000]}"#).unwrap();
    assert_eq!(kept.silence_ms(900), 900);
    // One a 2 s silence would have bridged still counts.
    let mut p = with(&[600; 8]);
    p.heard(LONGEST);
    assert_eq!(p.len(), 9);
}

#[test]
fn never_below_the_configured_silence() {
    assert_eq!(with(&[300; 20]).silence_ms(900), 900);
    // A config that already waits longer keeps its own.
    assert_eq!(with(&[1200; 20]).silence_ms(2500), 2500);
}

#[test]
fn one_long_pause_among_short_ones_does_not_move_it() {
    let mut pauses = vec![300; 19];
    pauses.push(1900);
    assert_eq!(with(&pauses).silence_ms(900), 900);
}

#[test]
fn old_pauses_are_forgotten() {
    let mut pauses = vec![1500; KEPT];
    pauses.extend(vec![300; KEPT]);
    let p = with(&pauses);
    assert_eq!(p.len(), KEPT);
    assert_eq!(p.silence_ms(900), 900);
}

#[test]
fn only_numbers_are_kept() {
    let p = with(&[1200, 1300]);
    assert_eq!(
        serde_json::to_string(&p).unwrap(),
        r#"{"pauses":[1200,1300]}"#
    );
    let back: Pace = serde_json::from_str(r#"{"pauses":[1200,1300]}"#).unwrap();
    assert_eq!(back, p);
    let empty: Pace = serde_json::from_str("{}").unwrap();
    assert!(empty.is_empty());
}

fn voice(adapt: bool) -> Arc<Voice> {
    let mut cfg = Config::default();
    cfg.voice.mode = VoiceMode::Pipeline;
    cfg.voice.wake = true;
    cfg.voice.output_device = "no such speaker (test)".into();
    cfg.voice.adapt_pauses = adapt;
    Voice::new(
        &cfg,
        async_channel::unbounded().0,
        Arc::new(crate::NoSecrets),
    )
}

#[test]
fn the_voice_listens_longer_for_him_with_adapt_pauses() {
    let v = voice(true);
    *v.pace.lock().unwrap() = with(&[1400; 10]);
    let s = v.vad_config().silence_ms;
    assert!(s > 1400 && s <= LONGEST, "{s}");
}

#[test]
fn without_adapt_pauses_the_config_is_used_as_it_is() {
    let v = voice(false);
    *v.pace.lock().unwrap() = with(&[1400; 10]);
    assert_eq!(v.vad_config().silence_ms, 900);
}

fn loud() -> Vec<i16> {
    (0..320)
        .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
        .collect()
}

/// Always hears the same words.
struct Said;

#[async_trait::async_trait]
impl cc_core::traits::SpeechToText for Said {
    async fn transcribe(&self, _: &cc_core::traits::AudioClip) -> cc_core::Result<String> {
        Ok("open my email".into())
    }
}

/// `hear` after he paused 400 ms (queued while transcribing) and went on.
async fn went_on(adapt: bool) -> Arc<Voice> {
    let mut v = voice(adapt);
    Arc::get_mut(&mut v).unwrap().stt = Arc::new(Said);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    for chunk in vec![vec![0; 320]; 20] {
        tx.send(chunk).unwrap();
    }
    for _ in 0..50 {
        tx.send(loud()).unwrap();
    }
    for chunk in vec![vec![0; 320]; 100] {
        tx.send(chunk).unwrap();
    }
    let first = cc_core::traits::AudioClip {
        samples: loud().repeat(50),
        sample_rate: 16_000,
    };
    v.hear(&mut rx, first).await.unwrap();
    v
}

#[tokio::test]
async fn a_pause_he_went_on_after_is_learnt_with_adapt_pauses() {
    let v = went_on(true).await;
    assert!(!v.pace.lock().unwrap().is_empty());
}

#[tokio::test]
async fn nothing_is_learnt_without_adapt_pauses() {
    let v = went_on(false).await;
    assert!(v.pace.lock().unwrap().is_empty());
}
