//! Spoken adjustments in the running session (SPEC §5.1): "talk slower",
//! "say that again", "shorter answers" are answered without a model call;
//! ordinary requests that share a word still reach the model; and none of
//! them is taken while a spoken question is open (the floor rules).

mod common;

use cc_assistant::approve::{Heard, ScriptedHearing};
use cc_assistant::voice::RecordingSounds;
use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::{ApproveBy, VoiceMode};
use common::approve::eventually;
use common::{CLICK, Running, Setup, start};
use std::sync::Arc;

fn reply(text: &str) -> &'static str {
    Box::leak(format!(r#"{{"action":"done","message":"{text}"}}"#).into_boxed_str())
}

fn heard(setup: Setup) -> (Running, Arc<RecordingSounds>) {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        voice: Some(VoiceMode::Pipeline),
        sounds: Some(sounds.clone()),
        ..setup
    });
    (s, sounds)
}

async fn finished(s: &Running) {
    s.agent("the turn ending", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
}

fn said(sounds: &RecordingSounds, text: &str) -> usize {
    sounds.lines().iter().filter(|l| *l == text).count()
}

#[tokio::test(flavor = "multi_thread")]
async fn talk_slower_is_answered_without_the_model() {
    let (s, sounds) = heard(Setup::default());
    s.send(UiCommand::Submit("talk slower".into()));
    eventually("the acknowledgement", || {
        sounds
            .lines()
            .iter()
            .any(|l| l.to_lowercase().contains("slow"))
    })
    .await;
    assert!(
        s.none_within(300, |e| matches!(
            e,
            UiEvent::Agent(AgentEvent::Started { .. })
        ))
        .await,
        "no turn started"
    );
    assert_eq!(s.model.calls(), 0, "no model call");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn say_that_again_repeats_the_last_reply() {
    let (s, sounds) = heard(Setup {
        replies: vec![reply("Tomorrow will be sunny.")],
        ..Setup::default()
    });
    s.send(UiCommand::Submit("what's the weather tomorrow".into()));
    finished(&s).await;
    eventually("the reply", || {
        said(&sounds, "Tomorrow will be sunny.") == 1
    })
    .await;
    s.send(UiCommand::Submit("say that again".into()));
    eventually("the reply repeated", || {
        said(&sounds, "Tomorrow will be sunny.") == 2
    })
    .await;
    assert_eq!(s.model.calls(), 1, "repeated, not asked again");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ordinary_requests_that_share_a_word_still_reach_the_model() {
    for request in [
        "play it louder on YouTube",
        "say that again in French",
        "make the text bigger",
    ] {
        let (s, _sounds) = heard(Setup {
            replies: vec![reply("Okay.")],
            ..Setup::default()
        });
        s.send(UiCommand::Submit(request.into()));
        s.agent(
            "the request started",
            |e| matches!(e, AgentEvent::Started { prompt, .. } if prompt == request),
        )
        .await;
        finished(&s).await;
        assert_eq!(s.model.calls(), 1, "{request}");
        s.quit().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn shorter_answers_reach_later_requests_but_not_the_system_prompt() {
    let (s, sounds) = heard(Setup {
        replies: vec![reply("It's three o'clock."), reply("Why did the chicken…")],
        ..Setup::default()
    });
    s.send(UiCommand::Submit("what time is it".into()));
    finished(&s).await;
    s.send(UiCommand::Submit("shorter answers please".into()));
    eventually("the acknowledgement", || sounds.lines().len() >= 2).await;
    assert_eq!(s.model.calls(), 1, "answered here");
    s.send(UiCommand::Submit("tell me a joke".into()));
    finished(&s).await;
    let requests = s.model.requests.lock().unwrap().clone();
    assert_eq!(requests.len(), 2);
    assert!(!requests[0].user.to_lowercase().contains("short"));
    assert!(
        requests[1].user.to_lowercase().contains("short"),
        "{}",
        requests[1].user
    );
    assert_eq!(
        requests[0].system, requests[1].system,
        "the system prompt stays the same (caching)"
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn no_spoken_adjustment_is_taken_while_a_question_is_open() {
    for words in ["talk slower", "say that again", "louder", "shorter answers"] {
        let hearing = Arc::new(ScriptedHearing::held([]));
        let (s, sounds) = heard(Setup {
            replies: vec![CLICK, reply("Done.")],
            control: true,
            approve_by: ApproveBy::Voice,
            hearing: Some(hearing.clone()),
            ..Setup::default()
        });
        s.send(UiCommand::Submit("click the button".into()));
        eventually("the question listening", || hearing.listening() == 1).await;
        let before = sounds.lines();
        s.send(UiCommand::Submit(words.into()));
        s.until(
            "the request held back",
            |e| matches!(e, UiEvent::Notice(n) if n.contains("waiting for your answer")),
        )
        .await;
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        assert_eq!(
            sounds.lines(),
            before,
            "{words:?} changed nothing while the question was open"
        );
        hearing.release(Heard::Said("no".into()));
        finished(&s).await;
        assert_eq!(
            s.model.calls(),
            2,
            "only the approved turn's two steps: {words:?} never became a request"
        );
        s.quit().await;
    }
}
