//! An install without `profile` makes exactly the sounds and spoken lines it
//! made before the eyes-free phase: no heard, working, failed or Stop-key tone
//! and no "Still working on it." unless `voice.state_cues` is on (the profile
//! turns it on), and the profile does make them. Heard through
//! `RecordingSounds`; nothing plays. The heard tone needs a microphone: it is
//! tested on the voice (`voice/working_tests.rs`).

mod common;

use cc_assistant::UiCommand;
use cc_assistant::voice::{Patience, RecordingSounds, STILL_WORKING, Sound, Tone};
use cc_core::AgentEvent;
use cc_core::config::{Config, VoiceMode};
use common::approve::eventually;
use common::{CLICK, Running, Setup, start};
use std::sync::Arc;
use std::time::Duration;

const HI: &str = r#"{"action":"done","message":"Hi there."}"#;

fn heard(setup: Setup) -> (Running, Arc<RecordingSounds>) {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        voice: Some(VoiceMode::Pipeline),
        sounds: Some(sounds.clone()),
        ..setup
    });
    (s, sounds)
}

/// The profile's own value of `voice.state_cues` (and `cues`), nothing else:
/// the rest of the profile (wake word, OpenAI voice) needs real devices.
fn as_the_profile(c: &mut Config) {
    let profile = cc_core::config::parse("profile = \"eyes_free\"").unwrap();
    c.voice.state_cues = profile.voice.state_cues;
    c.voice.cues = profile.voice.cues;
}

/// A turn that answers, one that fails, and the Stop key on a step waiting at
/// its card: everything heard.
async fn three_turns(setup: Setup) -> Vec<Sound> {
    let (s, sounds) = heard(Setup {
        replies: vec![HI, CLICK],
        control: true,
        ..setup
    });
    s.send(UiCommand::Submit("hello".into()));
    eventually("the reply spoken", || {
        sounds.lines().iter().any(|l| l == "Hi there.")
    })
    .await;
    s.send(UiCommand::Submit("click the button".into()));
    s.until("the confirm card", |e| {
        matches!(e, cc_assistant::UiEvent::Confirm { .. })
    })
    .await;
    s.send(UiCommand::StopAll);
    s.agent("the turn ending", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    // The model has no more replies: this one fails.
    s.send(UiCommand::Submit("and again".into()));
    eventually("the failure spoken", || {
        sounds
            .lines()
            .iter()
            .any(|l| l.starts_with("I couldn't finish that"))
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let all = sounds.all();
    s.quit().await;
    all
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_profile_nothing_new_is_played_or_said() {
    let all = three_turns(Setup::default()).await;
    let tones: Vec<_> = all.iter().filter(|s| matches!(s, Sound::Tone(_))).collect();
    assert_eq!(tones, Vec::<&Sound>::new(), "no new tones: {all:?}");
    let lines: Vec<_> = all
        .iter()
        .filter_map(|s| match s {
            Sound::Line(l) => Some(l.as_str()),
            Sound::Tone(_) => None,
        })
        .collect();
    assert_eq!(lines.len(), 2, "only the reply and the failure: {lines:?}");
    assert_eq!(lines[0], "Hi there.");
    assert!(lines[1].starts_with("I couldn't finish that"), "{lines:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_profile_adds_the_working_failed_and_stopped_tones() {
    let all = three_turns(Setup {
        tweak: Some(as_the_profile),
        ..Setup::default()
    })
    .await;
    let count = |t: Tone| all.iter().filter(|s| **s == Sound::Tone(t)).count();
    assert!(
        count(Tone::Working) >= 2,
        "a working tone per turn: {all:?}"
    );
    assert_eq!(count(Tone::Stopped), 1, "{all:?}");
    assert_eq!(count(Tone::Failed), 1, "{all:?}");
}

/// A turn whose model answers after 1.2 s, with "Still working on it." due
/// after 0.3 s of quiet: everything said.
async fn a_slow_turn(tweak: Option<fn(&mut Config)>) -> Vec<String> {
    let (s, sounds) = heard(Setup {
        replies: vec![HI],
        model_delay: Duration::from_millis(1200),
        patience: Some(Patience {
            first: Duration::from_millis(300),
            every: Duration::from_secs(60),
        }),
        tweak,
        ..Setup::default()
    });
    s.send(UiCommand::Submit("hello".into()));
    eventually("the reply spoken", || {
        sounds.lines().iter().any(|l| l == "Hi there.")
    })
    .await;
    let lines = sounds.lines();
    s.quit().await;
    lines
}

#[tokio::test(flavor = "multi_thread")]
async fn the_profile_says_still_working_in_a_long_silence() {
    let lines = a_slow_turn(Some(as_the_profile)).await;
    assert_eq!(
        lines,
        vec![STILL_WORKING.to_string(), "Hi there.".into()],
        "once while the model works, then the reply"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_profile_a_long_silence_stays_silent() {
    let lines = a_slow_turn(None).await;
    assert_eq!(lines, vec!["Hi there.".to_string()]);
}
