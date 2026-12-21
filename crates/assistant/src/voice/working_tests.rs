//! The working tone and "Still working on it." on a voice with no speaker
//! (nothing plays), heard through `RecordingSounds`, on tokio's paused clock.

use super::super::{Patience, RecordingSounds, STILL_WORKING, Tone, Voice, Waiting};
use crate::VoiceState;
use cc_core::config::{Config, VoiceMode};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// A voice that tells the state by ear (`voice.state_cues`, as the profile).
fn voice() -> (Arc<Voice>, Arc<RecordingSounds>) {
    voice_with(true)
}

fn voice_with(state_cues: bool) -> (Arc<Voice>, Arc<RecordingSounds>) {
    let mut cfg = Config::default();
    cfg.voice.state_cues = state_cues;
    cfg.voice.mode = VoiceMode::Pipeline;
    cfg.voice.output_device = "no such speaker (test)".into();
    let v = Voice::new(
        &cfg,
        async_channel::unbounded().0,
        Arc::new(crate::NoSecrets),
    );
    let sounds = Arc::new(RecordingSounds::default());
    v.set_sounds(sounds.clone());
    (v, sounds)
}

fn no_card() -> Waiting {
    Arc::new(|| false)
}

fn still(sounds: &RecordingSounds) -> usize {
    sounds
        .lines()
        .iter()
        .filter(|l| *l == STILL_WORKING)
        .count()
}

async fn wait(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

#[tokio::test(start_paused = true)]
async fn still_working_comes_after_six_quiet_seconds() {
    let (v, sounds) = voice();
    v.turn_started(Patience::default(), no_card());
    wait(5_500).await;
    assert_eq!(still(&sounds), 0);
    wait(1_000).await;
    assert_eq!(still(&sounds), 1);
    v.turn_ended();
}

#[tokio::test(start_paused = true)]
async fn without_state_cues_a_long_turn_is_as_quiet_as_before() {
    // The default config: no working tone, never "Still working on it.".
    let (v, sounds) = voice_with(false);
    v.turn_started(Patience::default(), no_card());
    wait(60_000).await;
    v.turn_ended();
    assert_eq!(sounds.all(), [], "nothing new heard");
    // The heard and failed tones are new too; the old ones still play.
    v.chime(Tone::Heard);
    v.chime(Tone::Failed);
    assert_eq!(sounds.all(), []);
    v.chime(Tone::Listening);
    v.chime(Tone::Done);
    v.chime(Tone::Waiting);
    assert_eq!(sounds.tones(), [Tone::Listening, Tone::Done, Tone::Waiting]);
}

#[tokio::test(start_paused = true)]
async fn stop_ends_the_still_working_timer() {
    let (v, sounds) = voice();
    v.turn_started(Patience::default(), no_card());
    wait(4_000).await;
    // The Stop key; the cancelled turn may still wait for its model reply.
    v.stop();
    wait(30_000).await;
    assert_eq!(still(&sounds), 0, "{:?}", sounds.all());
}

#[tokio::test(start_paused = true)]
async fn a_question_asked_aloud_restarts_the_wait() {
    let (v, sounds) = voice();
    v.turn_started(Patience::default(), no_card());
    wait(5_000).await;
    let question = "Shall I send the email to Bob?";
    let _ = v.ask_aloud(question).await;
    assert!(
        sounds.lines().iter().any(|l| l == question),
        "the question is heard like any line: {:?}",
        sounds.all()
    );
    wait(3_000).await;
    assert_eq!(still(&sounds), 0, "only 3 s since the question");
    v.turn_ended();
}

#[tokio::test(start_paused = true)]
async fn the_wait_starts_again_when_a_question_closes() {
    let (v, sounds) = voice();
    v.turn_started(Patience::default(), no_card());
    wait(3_000).await;
    {
        // The question and its answer window take 8 s.
        let _asking = v.floor().asking();
        wait(8_000).await;
        assert_eq!(still(&sounds), 0, "never during a question");
    }
    wait(3_000).await;
    assert_eq!(still(&sounds), 0, "only 3 s since the answer");
    wait(4_000).await;
    assert_eq!(still(&sounds), 1, "6 s since the answer");
    v.turn_ended();
}

#[tokio::test(start_paused = true)]
async fn never_while_the_user_is_speaking_a_command() {
    let (v, sounds) = voice();
    v.turn_started(Patience::default(), no_card());
    // "Juniper, how much longer?": the command is being recorded.
    v.state(VoiceState::Listening);
    wait(40_000).await;
    assert_eq!(still(&sounds), 0, "{:?}", sounds.all());
    v.state(VoiceState::Idle);
    wait(3_000).await;
    assert_eq!(still(&sounds), 0, "the silence starts after he spoke");
    v.turn_ended();
}

#[tokio::test(start_paused = true)]
async fn the_working_tone_waits_for_speech_only() {
    let (v, sounds) = voice();
    // A reply being spoken: no working tone over it.
    v.talking.store(true, Ordering::SeqCst);
    v.turn_started(Patience::default(), no_card());
    v.turn_ended();
    assert_eq!(sounds.count(Tone::Working), 0);
    // Nothing being said (a tone such as `heard` may still be queued: it is
    // not speech, and the working tone plays after it).
    v.talking.store(false, Ordering::SeqCst);
    v.turn_started(Patience::default(), no_card());
    v.turn_ended();
    assert_eq!(sounds.count(Tone::Working), 1);
}
