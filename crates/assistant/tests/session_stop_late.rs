//! What still came after a Stop (review of 2026-12-23): the memory's line, a
//! problem report's question, "still running" said again and again, a stale
//! count of background tasks; and a "stop" said while both the foreground and a
//! background step's question are there.

mod common;

use cc_assistant::approve::ScriptedHearing;
use cc_assistant::session::stop::STILL_RUNNING;
use cc_assistant::voice::RecordingSounds;
use cc_assistant::{StopSource, UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::{ConfirmPolicy, VoiceMode};
use cc_core::testing::MockTracker;
use cc_core::workers::is_background;
use common::approve::eventually;
use common::{CLICK, RISKY, Running, Setup, start};
use std::sync::Arc;
use std::time::Duration;

const FIND: &str = "find and download the latest FreeBSD ISO";
const START: &str = r#"{"action":"tool","name":"background","args":{"request":"x","title":"find and download the latest FreeBSD ISO"}}"#;
const LINE: &str = "I'll find and download the latest FreeBSD ISO and tell you when it's ready.";
const DONE: &str = r#"{"action":"done","message":"All done."}"#;
const NOTHING: &str = r#"{"action":"done","message":""}"#;
const STOPPED_BACKGROUND: &str = "Okay, I stopped your background task.";

fn session(setup: Setup) -> (Running, Arc<RecordingSounds>) {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        control: true,
        voice: Some(VoiceMode::Pipeline),
        sounds: Some(sounds.clone()),
        focused: Some(("Files", "Documents")),
        ..setup
    });
    (s, sounds)
}

fn stop(s: &Running) {
    s.send(UiCommand::StopFrom(StopSource::Shortcut));
}

async fn stopped(s: &Running) {
    s.until("the stop", |e| matches!(e, UiEvent::Stopped(_)))
        .await;
}

async fn ended(s: &Running) {
    s.agent("the turn's end", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
}

async fn begun(s: &Running, background: bool) {
    s.agent(
        "the start",
        |e| matches!(e, AgentEvent::Started { worker, .. } if is_background(*worker) == background),
    )
    .await;
}

fn said(sounds: &RecordingSounds, line: &str) -> usize {
    sounds.lines().iter().filter(|l| *l == line).count()
}

/// A background step waits for its answer while a request of his runs.
async fn both() -> (Running, Arc<RecordingSounds>, u64) {
    let (s, sounds) = session(Setup {
        replies: vec![RISKY, CLICK, DONE],
        back: true,
        confirm: Some(ConfirmPolicy::Risky),
        model_delay: Duration::from_millis(500),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("in the background, send it".into()));
    let UiEvent::Review { id, .. } = s
        .until("its card", |e| matches!(e, UiEvent::Review { .. }))
        .await
    else {
        unreachable!()
    };
    s.send(UiCommand::Submit("turn on dark mode".into()));
    begun(&s, false).await;
    (s, sounds, id)
}

/// It is the running turn's; with nothing in the foreground it answers the step.
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_said_while_both_run_is_the_foregrounds() {
    for words in ["stop", "no, stop"] {
        let (s, sounds, card) = both().await;
        s.send(UiCommand::Submit(words.into()));
        stopped(&s).await;
        ended(&s).await;
        assert_eq!(said(&sounds, STOPPED_BACKGROUND), 0, "{words}");
        s.send(UiCommand::Submit("stop".into()));
        s.until(
            "the step answered",
            |e| matches!(e, UiEvent::DismissCard(i) if *i == card),
        )
        .await;
        eventually("its line", || said(&sounds, STOPPED_BACKGROUND) == 1).await;
        s.quit().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_that_names_the_background_is_the_backgrounds() {
    let (s, sounds, card) = both().await;
    s.send(UiCommand::Submit("stop the background task".into()));
    s.until(
        "the step answered",
        |e| matches!(e, UiEvent::DismissCard(i) if *i == card),
    )
    .await;
    eventually("its line", || said(&sounds, STOPPED_BACKGROUND) == 1).await;
    s.agent("the foreground goes on", |e| {
        matches!(e, AgentEvent::Reply { worker: 0, .. })
    })
    .await;
    s.quit().await;
}

/// The memory was still being asked as he pressed Stop: it keeps what he said
/// and shows it, but says nothing.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_learnt_is_said_after_a_stop() {
    for (learnt, keeps) in [
        (
            r#"{"save":[{"kind":"fact","text":"Doctor is Dr. Lee","say":"your doctor is Dr. Lee"}]}"#,
            true,
        ),
        (r#"{"save":[]}"#, false),
    ] {
        let (s, sounds) = session(Setup {
            replies: vec![NOTHING, learnt],
            learn: true,
            model_delay: Duration::from_millis(400),
            ..Setup::default()
        });
        let words = "remember that my doctor is Dr Lee";
        s.send(UiCommand::Submit(words.into()));
        ended(&s).await;
        eventually("the memory asked", || s.model.calls() == 2).await;
        stop(&s);
        stopped(&s).await;
        if keeps {
            s.until(
                "what was kept",
                |e| matches!(e, UiEvent::Notice(n) if n.contains("Dr. Lee")),
            )
            .await;
        }
        tokio::time::sleep(Duration::from_millis(700)).await;
        assert!(sounds.lines().is_empty(), "{:?}", sounds.lines());
        s.quit().await;
    }
}

/// Once per task, and never as a reply: that would open the follow-up window
/// ("say that again" repeats the last reply, so it tells them apart).
#[tokio::test(flavor = "multi_thread")]
async fn still_running_is_said_once_and_is_no_reply() {
    let (s, sounds) = session(Setup {
        replies: vec![START, DONE, DONE],
        back: true,
        confirm: Some(ConfirmPolicy::Never),
        model_delay: Duration::from_millis(1500),
        tweak: Some(|c| c.voice.spoken_adjustments = true),
        ..Setup::default()
    });
    s.send(UiCommand::Submit(FIND.into()));
    begun(&s, true).await;
    eventually("the line", || said(&sounds, LINE) == 1).await;
    // Asked for since: the task is no longer what a Stop is about.
    s.send(UiCommand::Submit("what is two plus two".into()));
    begun(&s, false).await;
    stop(&s);
    eventually("what goes on", || said(&sounds, STILL_RUNNING) == 1).await;
    stopped(&s).await;
    stop(&s);
    stopped(&s).await;
    s.until(
        "shown again all the same",
        |e| matches!(e, UiEvent::Notice(n) if n == STILL_RUNNING),
    )
    .await;
    s.send(UiCommand::Submit("say that again".into()));
    eventually("the last reply", || said(&sounds, LINE) == 2).await;
    assert_eq!(sounds.lines(), [LINE, STILL_RUNNING, LINE]);
    s.quit().await;
}

/// The chosen task still waited its turn behind another one.
#[tokio::test(flavor = "multi_thread")]
async fn the_pill_counts_right_after_a_waiting_task_was_stopped() {
    let (s, _) = session(Setup {
        replies: vec![CLICK, START, DONE, DONE],
        back: true,
        confirm: Some(ConfirmPolicy::Never),
        model_delay: Duration::from_millis(600),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("in the background, tidy up".into()));
    begun(&s, true).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    s.send(UiCommand::Submit(FIND.into()));
    s.until("both counted", |e| matches!(e, UiEvent::Background(2)))
        .await;
    stop(&s);
    let counted = |e: &UiEvent| matches!(e, UiEvent::Background(1) | UiEvent::Stopped(_));
    let first = s.until("the count", counted).await;
    assert!(matches!(first, UiEvent::Background(1)), "{first:?}");
    stopped(&s).await;
    s.quit().await;
}

/// A complaint is due an offer, but not as the turn he stopped ends.
#[tokio::test(flavor = "multi_thread")]
async fn no_report_is_offered_as_a_stopped_turn_ends() {
    let hearing = Arc::new(ScriptedHearing::answers(["no"]));
    let (s, _) = session(Setup {
        report: true,
        hearing: Some(hearing.clone()),
        tracker: Some(Arc::new(MockTracker::new())),
        model_delay: Duration::from_millis(300),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("open my email".into()));
    ended(&s).await;
    let again = "that didn't work, try the other button";
    s.send(UiCommand::Submit(again.into()));
    begun(&s, false).await;
    stop(&s);
    ended(&s).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(hearing.says(), 0, "{:?}", hearing.said());
    s.quit().await;
}
