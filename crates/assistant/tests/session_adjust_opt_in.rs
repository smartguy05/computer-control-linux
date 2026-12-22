//! Without `voice.spoken_adjustments` (an install without the eyes-free
//! profile), "louder", "pardon", "say that again" and "keep it short" are
//! requests like any other, as before the profile: they reach the model and
//! nothing new is said. With it on but nothing spoken (voice off), a typed
//! "louder" is never swallowed without an answer: it reaches the model too.

mod common;

use cc_assistant::UiCommand;
use cc_assistant::voice::RecordingSounds;
use cc_core::AgentEvent;
use cc_core::config::{Config, VoiceMode};
use common::approve::eventually;
use common::{Running, Setup, start};
use std::sync::Arc;

const OKAY: &str = r#"{"action":"done","message":"Okay."}"#;

const ADJUSTMENTS: [&str; 7] = [
    "louder",
    "quieter",
    "talk slower",
    "faster",
    "pardon",
    "say that again",
    "keep it short",
];

fn adjustments_on(c: &mut Config) {
    c.voice.spoken_adjustments = true;
}

fn heard(setup: Setup) -> (Running, Arc<RecordingSounds>) {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        sounds: Some(sounds.clone()),
        replies: vec![OKAY],
        ..setup
    });
    (s, sounds)
}

/// `words` reached the model, and the only line said was its reply.
async fn reaches_the_model(s: Running, sounds: &RecordingSounds, words: &str, spoken: bool) {
    s.send(UiCommand::Submit(words.into()));
    s.agent(
        "the request started",
        |e| matches!(e, AgentEvent::Started { prompt, .. } if prompt == words),
    )
    .await;
    s.agent("the turn ending", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    assert_eq!(s.model.calls(), 1, "{words:?} was a request");
    if spoken {
        eventually("the reply said", || {
            sounds.lines().iter().any(|l| l == "Okay.")
        })
        .await;
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
    let expected: Vec<String> = if spoken { vec!["Okay.".into()] } else { vec![] };
    assert_eq!(sounds.lines(), expected, "{words:?}: nothing new said");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_key_the_adjustments_are_ordinary_requests() {
    for words in ADJUSTMENTS {
        let (s, sounds) = heard(Setup {
            voice: Some(VoiceMode::Pipeline),
            ..Setup::default()
        });
        reaches_the_model(s, &sounds, words, true).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn with_the_key_but_nothing_spoken_a_typed_adjustment_is_answered_by_the_model() {
    for words in ["louder", "pardon", "talk slower"] {
        let (s, sounds) = heard(Setup {
            voice: Some(VoiceMode::Off),
            tweak: Some(adjustments_on),
            ..Setup::default()
        });
        reaches_the_model(s, &sounds, words, false).await;
    }
}
