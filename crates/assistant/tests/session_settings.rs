//! The settings window and the running session: it opens only on the user's
//! own command, and a restart for new settings stops every turn, skips a
//! step that waits for approval (never runs it) and hands the channels back
//! with the UI channel still open.

mod common;

use cc_assistant::session::{Ended, Request};
use cc_assistant::{UiCommand, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::ConfirmPolicy;
use cc_core::testing::DesktopCall;
use cc_core::workers::is_background;
use common::{CLICK, PATIENCE, RISKY, Running, Setup, start};

fn clicked(calls: &[DesktopCall]) -> bool {
    calls.iter().any(|c| matches!(c, DesktopCall::Click(..)))
}

/// Wait for `run_restartable` to end; its channels on a restart.
async fn ended(s: &mut Running) -> Ended {
    let rx = s.ended.take().expect("a restartable session");
    tokio::time::timeout(PATIENCE, rx)
        .await
        .expect("the session ends")
        .expect("the session ends without a panic")
}

#[tokio::test(flavor = "multi_thread")]
async fn the_settings_command_opens_the_window_through_the_panel() {
    let s = start(Setup {
        overlay: true,
        ..Setup::default()
    });
    s.send(UiCommand::Settings);
    s.until("the settings window", |e| matches!(e, UiEvent::Settings))
        .await;
    // `<app> settings` over the socket is the same command.
    s.request(Request::Command(UiCommand::Settings));
    s.until("the settings window again", |e| {
        matches!(e, UiEvent::Settings)
    })
    .await;
    assert_eq!(
        s.model.calls(),
        0,
        "no model call: the model has no part in it"
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_settings_do_not_open_while_the_model_is_working_on_the_desktop() {
    // The model could click the panel's button or the tray's item, or type
    // `<app> settings`: while a request runs (and waits for no answer) the
    // command only says when the window can open.
    let s = start(Setup {
        replies: vec![CLICK, r#"{"action":"done","message":"Done."}"#],
        control: true,
        confirm: Some(ConfirmPolicy::Never),
        model_delay: std::time::Duration::from_millis(800),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("click the button".into()));
    s.agent("the turn", |e| {
        matches!(e, AgentEvent::Started { worker: 0, .. })
    })
    .await;
    s.send(UiCommand::Settings);
    s.request(Request::Command(UiCommand::Settings));
    let told = std::cell::Cell::new(0);
    let seen = s
        .until("the turn's end", |e| {
            if matches!(e, UiEvent::Notice(n) if n.contains("settings") && n.contains("Stop")) {
                told.set(told.get() + 1);
            }
            matches!(
                e,
                UiEvent::Settings | UiEvent::Agent(AgentEvent::Finished { worker: 0 })
            )
        })
        .await;
    assert!(
        !matches!(seen, UiEvent::Settings),
        "no settings window while the model was working"
    );
    assert_eq!(told.get(), 2, "both commands say what to do instead");
    // Afterwards the user's command opens it.
    s.send(UiCommand::Settings);
    s.until("the settings window", |e| matches!(e, UiEvent::Settings))
        .await;
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_settings_open_while_a_step_waits_for_the_users_answer() {
    // The model is stopped then: the click is the user's.
    let s = start(Setup {
        replies: vec![CLICK],
        control: true,
        confirm: Some(ConfirmPolicy::Every),
        ..Setup::default()
    });
    s.send(UiCommand::Submit("click the button".into()));
    s.until("the confirmation", |e| {
        matches!(e, UiEvent::Confirm { worker: 0, .. })
    })
    .await;
    s.send(UiCommand::Settings);
    s.until("the settings window", |e| matches!(e, UiEvent::Settings))
        .await;
    assert!(!clicked(&s.desktop.calls()), "opening it approves nothing");
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_to_open_the_settings_is_an_ordinary_request_for_the_model() {
    // Words are never the settings command: only the user's click or command is.
    let s = start(Setup {
        replies: vec![r#"{"action":"done","message":"I cannot change my settings."}"#],
        ..Setup::default()
    });
    s.send(UiCommand::Submit("open your settings".into()));
    s.agent("the turn", |e| {
        matches!(e, AgentEvent::Finished { worker: 0 })
    })
    .await;
    assert!(
        s.none_within(300, |e| matches!(e, UiEvent::Settings)).await,
        "no settings window from words"
    );
    s.quit().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_while_a_step_waits_for_approval_skips_it() {
    let mut s = start(Setup {
        replies: vec![CLICK],
        control: true,
        confirm: Some(ConfirmPolicy::Every),
        restartable: true,
        ..Setup::default()
    });
    s.send(UiCommand::Submit("click the button".into()));
    s.until("the confirmation", |e| {
        matches!(e, UiEvent::Confirm { worker: 0, .. })
    })
    .await;
    s.send(UiCommand::Restart);
    s.until(
        "the restart said",
        |e| matches!(e, UiEvent::Notice(n) if n.contains("settings")),
    )
    .await;
    let Ended::Restart(channels) = ended(&mut s).await else {
        panic!("a restart, not a quit");
    };
    assert!(!clicked(&s.desktop.calls()), "the waiting step never ran");
    assert!(
        !channels.ui.is_closed(),
        "the panel and overlay keep their channel"
    );
    assert!(!s.ui.is_closed());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_while_a_background_step_waits_skips_it_too() {
    let mut s = start(Setup {
        replies: vec![RISKY],
        control: true,
        back: true,
        restartable: true,
        ..Setup::default()
    });
    s.send(UiCommand::Submit(
        "in the background, send the message".into(),
    ));
    s.until(
        "the background review",
        |e| matches!(e, UiEvent::Review { worker, .. } if is_background(*worker)),
    )
    .await;
    s.send(UiCommand::Restart);
    assert!(matches!(ended(&mut s).await, Ended::Restart(_)));
    assert!(
        !clicked(&s.back.screen.calls()),
        "the background step never ran"
    );
    assert_eq!(
        s.life.stopped.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "the back desk is stopped, as on Quit"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn quit_still_ends_a_restartable_session_and_closes_the_ui() {
    let mut s = start(Setup {
        restartable: true,
        ..Setup::default()
    });
    s.send(UiCommand::Quit);
    assert!(matches!(ended(&mut s).await, Ended::Quit));
    let drained =
        tokio::time::timeout(PATIENCE, async { while s.ui.recv().await.is_ok() {} }).await;
    assert!(drained.is_ok(), "Quit closes the UI channel");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restarted_session_runs_on_the_channels_it_was_given_back() {
    let mut s = start(Setup {
        restartable: true,
        ..Setup::default()
    });
    s.send(UiCommand::Restart);
    let Ended::Restart(channels) = ended(&mut s).await else {
        panic!("a restart");
    };
    let cfg = common::config(&Setup::default(), s.dir.path());
    let parts = cc_assistant::Parts::new(
        &cfg,
        cc_assistant::Host {
            desktop: None,
            back: None,
            platform: cc_tools::Platform {
                launcher: std::sync::Arc::new(cc_core::testing::MockLauncher::default()),
                index: None,
            },
            secrets: std::sync::Arc::new(cc_assistant::NoSecrets),
            privacy: s.privacy.clone(),
        },
    )
    .unwrap();
    let again = tokio::spawn(cc_assistant::session::run(
        cfg,
        parts,
        cc_assistant::Shell::default(),
        channels,
    ));
    // The same command sender and UI receiver reach the new session.
    s.send(UiCommand::Settings);
    s.until("the new session's answer", |e| {
        matches!(e, UiEvent::Settings)
    })
    .await;
    s.send(UiCommand::Quit);
    tokio::time::timeout(PATIENCE, again)
        .await
        .unwrap()
        .unwrap();
}
