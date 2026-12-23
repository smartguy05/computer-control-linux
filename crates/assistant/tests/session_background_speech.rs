//! A background task's speech budget (B2, the owner: "it gave me a too long
//! explanation of each step, it should just give a confirmation. It also read
//! out the whole command for approvals instead of saying what the command
//! does"): a short confirmation as it starts, silence while it works, a short
//! plain question only when it needs his answer, and one short line at the end.

mod common;

use cc_assistant::voice::RecordingSounds;
use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::{ConfirmPolicy, VoiceMode};
use cc_core::session::Decision;
use cc_core::workers::is_background;
use common::approve::eventually;
use common::{Setup, start};
use std::sync::Arc;

const TYPE: &str = r#"{"action":"type","text":"wget -c https://download.fedoraproject.org/pub/fedora/linux/releases/41/Workstation/x86_64/iso/Fedora-Workstation-Live-x86_64-41-1.4.iso","message":"Type the download command","say":"Now I am typing a wget command with the continue flag so that the download of the Fedora Workstation image can resume if the connection drops."}"#;
const ENTER: &str = r#"{"action":"key","text":"return","message":"Run the download command","review":true,"say":"This is completely safe. It runs wget, which fetches the ISO over HTTPS into your home folder. Shall I go ahead?"}"#;
const HAND_OFF: &str = r#"{"action":"tool","name":"hand_off","args":{"summary":"I downloaded the Fedora 41 Workstation live image with wget. It is 2.3 GB and took four minutes.","title":"Fedora 41"}}"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_background_task_says_little_and_never_the_command() {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        replies: vec![TYPE, ENTER, HAND_OFF],
        control: true,
        back: true,
        confirm: Some(ConfirmPolicy::Risky),
        voice: Some(VoiceMode::Pipeline),
        sounds: Some(sounds.clone()),
        ..Setup::default()
    });
    s.send(UiCommand::Submit(
        "in the background, download the latest fedora iso".into(),
    ));
    let review = s
        .until(
            "the background review",
            |e| matches!(e, UiEvent::Review { worker, .. } if is_background(*worker)),
        )
        .await;
    let UiEvent::Review { id, .. } = review else {
        unreachable!()
    };
    let question = "Your background task wants to download a file from download.fedoraproject.org. Shall I let it?";
    eventually("the question", || {
        sounds.lines().iter().any(|l| l == question)
    })
    .await;
    s.send(UiCommand::Confirm {
        id,
        decision: Decision::Run,
    });
    s.agent(
        "the task ending",
        |e| matches!(e, AgentEvent::Finished { worker } if is_background(*worker)),
    )
    .await;
    let end = "I downloaded the Fedora 41 Workstation live image with wget.";
    eventually("the end", || sounds.lines().iter().any(|l| l == end)).await;
    let lines = sounds.lines();
    assert_eq!(
        lines,
        [
            "Okay, I'm working on that in the background.",
            question,
            end
        ],
        "a confirmation, the question, the end: nothing else"
    );
    for l in &lines {
        assert!(!l.contains("-c ") && !l.contains("https"), "{l}");
        assert!(!l.contains("completely safe"), "the model's words: {l}");
        assert!(l.split_whitespace().count() <= 20, "short: {l}");
    }
    s.quit().await;
}

/// Stopping a background task by voice is heard: one short line, never only
/// the panel's notice.
#[tokio::test(flavor = "multi_thread")]
async fn stopping_a_background_task_by_voice_says_so() {
    let sounds = Arc::new(RecordingSounds::default());
    let s = start(Setup {
        replies: vec![TYPE, ENTER, HAND_OFF],
        control: true,
        back: true,
        confirm: Some(ConfirmPolicy::Risky),
        voice: Some(VoiceMode::Pipeline),
        sounds: Some(sounds.clone()),
        ..Setup::default()
    });
    s.send(UiCommand::Submit(
        "in the background, download the latest fedora iso".into(),
    ));
    s.until(
        "the background review",
        |e| matches!(e, UiEvent::Review { worker, .. } if is_background(*worker)),
    )
    .await;
    eventually("the question", || {
        sounds
            .lines()
            .iter()
            .any(|l| l.ends_with("Shall I let it?"))
    })
    .await;
    s.send(UiCommand::Submit("stop the background task".into()));
    s.agent(
        "the task ending",
        |e| matches!(e, AgentEvent::Finished { worker } if is_background(*worker)),
    )
    .await;
    let stopped = "Okay, I stopped your background task.";
    eventually("the stop said", || {
        sounds.lines().iter().any(|l| l == stopped)
    })
    .await;
    assert_eq!(
        sounds.lines().iter().filter(|l| *l == stopped).count(),
        1,
        "once: {:?}",
        sounds.lines()
    );
    s.quit().await;
}
