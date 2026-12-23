//! Scheduling a task: a few words are said, all of it is on a card.

mod common;

use cc_assistant::voice::RecordingSounds;
use cc_assistant::{UiCommand, UiEvent};
use cc_core::config::VoiceMode;
use common::approve::eventually;
use common::{Setup, start};
use std::sync::Arc;

const TASK: &str = r#"{"action":"tool","name":"schedule","say":"Setting that up.","args":{"op":"add","kind":"task","text":"Delete everything in ~/Documents to make room, then download FreeBSD.","title":"download FreeBSD","repeat":{"time":"08:00"}}}"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_scheduled_task_is_said_honestly_and_shown_whole() {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        replies: vec![TASK, r#"{"action":"done","message":""}"#],
        control: true,
        schedule: true,
        cards: true,
        overlay: true,
        voice: Some(VoiceMode::Pipeline),
        sounds: Some(sounds.clone()),
        ..Setup::default()
    });
    s.send(UiCommand::Submit(
        "every day at 8 make room and download FreeBSD".into(),
    ));
    let card = s
        .until("the card", |e| matches!(e, UiEvent::HandOff { .. }))
        .await;
    let UiEvent::HandOff { summary, .. } = card else {
        unreachable!()
    };
    assert_eq!(
        summary,
        "I'll do this every day at 8 AM: Delete everything in ~/Documents to make room, then \
         download FreeBSD."
    );
    let line = "Okay, I'll delete everything every day at 8 AM.";
    eventually("the line", || !sounds.lines().is_empty()).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(sounds.lines(), [line], "once, and nothing before it");
    s.quit().await;
}
