//! Always knowing the state (SPEC §5.2) and hearing each step (SPEC §3
//! `narrate_steps`), in the running session. There is no speaker: the voice
//! tells a `RecordingSounds` (`Parts::sounds`) each line and tone it makes
//! heard, so the order of tones and lines can be checked without audio.

mod common;

use cc_assistant::UiCommand;
use cc_assistant::voice::{RecordingSounds, Sound, Tone};
use cc_core::AgentEvent;
use cc_core::config::{Config, ConfirmPolicy, VoiceMode};
use common::approve::eventually;
use common::{CLICK, Running, Setup, start};
use std::sync::Arc;

fn reply(text: &str) -> String {
    format!(r#"{{"action":"done","message":"{text}"}}"#)
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// `voice.state_cues` on, as the profile has it (off, an install sounds as
/// before: `session_default_sounds.rs`).
fn state_cues(c: &mut Config) {
    c.voice.state_cues = true;
}

/// A session with a voice (pipeline, no speaker) that records what it makes heard.
fn heard(setup: Setup) -> (Running, Arc<RecordingSounds>) {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        voice: Some(VoiceMode::Pipeline),
        sounds: Some(sounds.clone()),
        ..setup
    });
    (s, sounds)
}

fn position(sounds: &[Sound], pick: impl Fn(&Sound) -> bool) -> Option<usize> {
    sounds.iter().position(pick)
}

fn is_line(prefix: &'static str) -> impl Fn(&Sound) -> bool {
    move |s| matches!(s, Sound::Line(l) if l.starts_with(prefix))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_plays_the_working_tone_once_before_the_reply() {
    let (s, sounds) = heard(Setup {
        replies: vec![leak(reply("Hi there."))],
        tweak: Some(state_cues),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("hello".into()));
    eventually("the reply spoken", || {
        sounds.lines().iter().any(|l| l == "Hi there.")
    })
    .await;
    let all = sounds.all();
    let working = position(&all, |s| *s == Sound::Tone(Tone::Working)).expect("working tone");
    let line = position(&all, is_line("Hi there.")).unwrap();
    assert!(working < line, "{all:?}");
    assert_eq!(sounds.count(Tone::Working), 1, "once, not looping: {all:?}");
    assert_eq!(sounds.count(Tone::Failed), 0);
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_turn_plays_the_failed_tone_before_saying_so() {
    // The mock model has no reply: the turn fails.
    let (s, sounds) = heard(Setup {
        tweak: Some(state_cues),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("hello".into()));
    eventually("the failure spoken", || {
        sounds
            .lines()
            .iter()
            .any(|l| l.starts_with("I couldn't finish that"))
    })
    .await;
    let all = sounds.all();
    let failed = position(&all, |s| *s == Sound::Tone(Tone::Failed)).expect("failed tone");
    let line = position(&all, is_line("I couldn't finish that")).unwrap();
    assert!(
        failed < line,
        "the tone comes first, then the words: {all:?}"
    );
    assert_eq!(sounds.count(Tone::Failed), 1);
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_plays_the_stopped_tone_once() {
    // A turn waiting at its confirm card, then the Stop key.
    let (s, sounds) = heard(Setup {
        replies: vec![CLICK, leak(reply("Done."))],
        control: true,
        tweak: Some(state_cues),
        ..Setup::default()
    });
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
    eventually("the stopped tone", || sounds.count(Tone::Stopped) > 0).await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert_eq!(sounds.count(Tone::Stopped), 1, "{:?}", sounds.all());
    assert_eq!(sounds.count(Tone::Failed), 0, "a stop is not a failure");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_switch_silences_every_tone() {
    let (s, sounds) = heard(Setup {
        replies: vec![leak(reply("Hi there."))],
        tweak: Some(|c: &mut Config| {
            c.voice.state_cues = true;
            c.voice.cues = false;
        }),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("hello".into()));
    eventually("the reply spoken", || {
        sounds.lines().iter().any(|l| l == "Hi there.")
    })
    .await;
    s.send(UiCommand::Submit("and again".into()));
    eventually("the failure spoken", || {
        sounds
            .lines()
            .iter()
            .any(|l| l.starts_with("I couldn't finish that"))
    })
    .await;
    s.send(UiCommand::StopAll);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(sounds.tones(), [], "voice.cues = false: no tones at all");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn each_step_is_announced_when_narrate_steps_is_on() {
    let (s, sounds) = heard(Setup {
        replies: vec![CLICK, leak(reply(""))],
        control: true,
        confirm: Some(ConfirmPolicy::Never),
        tweak: Some(|c: &mut Config| c.voice.narrate_steps = true),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("click the button".into()));
    s.agent("the step ran", |e| {
        matches!(e, AgentEvent::Executed { worker: 0, .. })
    })
    .await;
    eventually("the step announced", || {
        sounds.lines().iter().any(|l| l == "Clicking the button.")
    })
    .await;
    let lines = sounds.lines();
    assert!(
        lines.iter().all(|l| !l.contains("0.5")),
        "never coordinates: {lines:?}"
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn without_narrate_steps_a_step_is_not_announced() {
    let (s, sounds) = heard(Setup {
        replies: vec![CLICK, leak(reply(""))],
        control: true,
        confirm: Some(ConfirmPolicy::Never),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("click the button".into()));
    s.agent("the turn ending", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(
        !sounds.lines().iter().any(|l| l.starts_with("Clicking")),
        "{:?}",
        sounds.lines()
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_background_tasks_steps_are_never_announced() {
    // It acts on the hidden back desk; its hand-off says how it went.
    let (s, sounds) = heard(Setup {
        replies: vec![CLICK, leak(reply(""))],
        control: true,
        back: true,
        confirm: Some(ConfirmPolicy::Never),
        tweak: Some(|c: &mut Config| c.voice.narrate_steps = true),
        ..Setup::default()
    });
    s.send(UiCommand::Submit(
        "in the background, click the button".into(),
    ));
    s.agent("the background step planned", |e| {
        matches!(e, AgentEvent::Planned { worker, .. } if cc_core::workers::is_background(*worker))
    })
    .await;
    s.agent("the background step ran", |e| {
        matches!(e, AgentEvent::Executed { worker, .. } if cc_core::workers::is_background(*worker))
    })
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(
        !sounds.lines().iter().any(|l| l.starts_with("Clicking")),
        "{:?}",
        sounds.lines()
    );
    s.quit().await;
}
