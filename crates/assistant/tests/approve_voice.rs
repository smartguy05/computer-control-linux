//! Spoken approvals under `approve_by = "voice"` (SPEC §4.1, §4.6), through the
//! real agent loop: MockModel + MockDesktop + a VoiceConfirmer answered by a
//! scripted voice. Nothing risky may run because of silence, noise, a failure or
//! a timeout, and nothing on screen can run a step.

mod common;

use cc_assistant::UiEvent;
use cc_assistant::approve::{Heard, MAX_REPEATS, ScriptedHearing, UNHEARD_NOTICE};
use cc_core::CoreError;
use cc_core::config::{ApproveBy, ConfirmPolicy};
use cc_core::session::question::{self, NOT_CAUGHT, WONT_DO};
use cc_core::session::{Ask, Confirmer, Decision};
use common::approve::*;

const VOICE: ApproveBy = ApproveBy::Voice;

#[tokio::test]
async fn yes_runs_the_step() {
    let v = voiced(VOICE, ScriptedHearing::answers(["Yes."]), 2);
    let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    assert!(turn(&mut a, "send it").await.is_ok());
    assert_eq!(clicks(&desktop), 1);
    let said = v.hearing.said();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].ends_with('?'), "a yes/no question: {said:?}");
    assert_eq!(v.hearing.listens(), 1);
}

#[tokio::test]
async fn no_skips_the_step_and_says_so() {
    let v = voiced(VOICE, ScriptedHearing::answers(["No."]), 2);
    let (mut a, model, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    assert!(turn(&mut a, "send it").await.is_ok(), "the turn goes on");
    assert_eq!(clicks(&desktop), 0);
    assert_eq!(v.hearing.said().last().map(String::as_str), Some(WONT_DO));
    assert_eq!(
        model.calls(),
        2,
        "the model heard it was skipped and finished"
    );
}

#[tokio::test]
async fn stop_cancels_the_whole_turn_like_the_stop_key() {
    let v = voiced(VOICE, ScriptedHearing::answers(["Stop!"]), 2);
    let (mut a, model, desktop) = agent(
        &[CLICK, CLICK2, DONE],
        v.confirmer.clone(),
        ConfirmPolicy::Every,
    );
    assert!(matches!(
        turn(&mut a, "send it").await,
        Err(CoreError::Cancelled)
    ));
    assert_eq!(clicks(&desktop), 0, "no later step ran");
    assert_eq!(model.calls(), 1);
    assert_eq!(v.stops(), 1, "the turn was cancelled the Stop key's way");
    assert_eq!(v.hearing.stops(), 1, "and the user heard it stop");
}

#[tokio::test]
async fn no_answer_in_time_skips() {
    let v = voiced(VOICE, ScriptedHearing::answers([]), 2);
    let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    assert!(turn(&mut a, "send it").await.is_ok());
    assert_eq!(clicks(&desktop), 0);
    assert_eq!(v.hearing.said().last().map(String::as_str), Some(WONT_DO));
}

#[tokio::test]
async fn unclear_twice_skips() {
    let v = voiced(
        VOICE,
        ScriptedHearing::answers(["the cat", "blue", "yes"]),
        1,
    );
    let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    assert!(turn(&mut a, "send it").await.is_ok());
    assert_eq!(clicks(&desktop), 0);
    assert_eq!(v.hearing.listens(), 2);
    assert!(v.hearing.said()[1].starts_with(NOT_CAUGHT));
}

#[tokio::test]
async fn a_high_risk_bare_yes_gets_one_explicit_re_ask_then_the_verb_runs() {
    let buy = action(BUY);
    let verb = question::step_verb(&buy, None);
    let v = voiced(
        VOICE,
        ScriptedHearing::answers(["yes", &format!("yes, {verb} it")]),
        2,
    );
    let (mut a, _, desktop) = agent(&[BUY, DONE], v.confirmer.clone(), ConfirmPolicy::Risky);
    assert!(turn(&mut a, "buy the kettle").await.is_ok());
    assert_eq!(clicks(&desktop), 1);
    let said = v.hearing.said();
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(said[1], question::explicit_question(&buy, None));
}

#[tokio::test]
async fn a_second_bare_yes_at_high_risk_skips() {
    let v = voiced(VOICE, ScriptedHearing::answers(["yes", "yeah", "yes"]), 2);
    let (mut a, _, desktop) = agent(&[BUY, DONE], v.confirmer.clone(), ConfirmPolicy::Risky);
    assert!(turn(&mut a, "buy the kettle").await.is_ok());
    assert_eq!(clicks(&desktop), 0);
    assert_eq!(v.hearing.listens(), 2);
    assert_eq!(v.hearing.said().last().map(String::as_str), Some(WONT_DO));
}

#[tokio::test]
async fn a_wrong_verb_never_runs() {
    let v = voiced(
        VOICE,
        ScriptedHearing::answers(["yes, delete it", "yes, send it", "yes, show it"]),
        2,
    );
    let (mut a, _, desktop) = agent(&[BUY, DONE], v.confirmer.clone(), ConfirmPolicy::Risky);
    assert!(turn(&mut a, "buy the kettle").await.is_ok());
    assert_eq!(clicks(&desktop), 0);
}

#[tokio::test]
async fn repeat_re_asks_without_burning_a_retry_but_is_capped() {
    let v = voiced(
        VOICE,
        ScriptedHearing::answers(["Pardon?", "the cat", "yes"]),
        1,
    );
    let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    assert!(turn(&mut a, "send it").await.is_ok());
    assert_eq!(clicks(&desktop), 1);

    let v = voiced(VOICE, ScriptedHearing::answers(["what?"; 8]), 2);
    let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    assert!(turn(&mut a, "send it").await.is_ok());
    assert_eq!(clicks(&desktop), 0);
    assert_eq!(v.hearing.listens(), MAX_REPEATS as usize + 1);
}

#[tokio::test]
async fn silence_artefacts_are_no_answer() {
    for t in ["Thank you.", "[BLANK_AUDIO]", "", "you"] {
        let v = voiced(VOICE, ScriptedHearing::answers([t]), 2);
        let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
        assert!(turn(&mut a, "send it").await.is_ok());
        assert_eq!(clicks(&desktop), 0, "{t:?}");
    }
}

#[tokio::test]
async fn no_microphone_stt_error_or_speaker_skips_and_never_runs() {
    for hearing in [
        ScriptedHearing::heard([Heard::Failed("no microphone".into())]),
        ScriptedHearing::heard([Heard::Failed("whisper failed".into())]),
        ScriptedHearing::answers(["yes"]).no_speaker(),
    ] {
        let v = voiced(VOICE, hearing, 2);
        let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
        assert!(turn(&mut a, "send it").await.is_ok());
        assert_eq!(clicks(&desktop), 0);
    }
    let v = voiced(VOICE, ScriptedHearing::answers(["yes"]).no_speaker(), 2);
    let (mut a, _, _) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    assert!(turn(&mut a, "send it").await.is_ok());
    assert_eq!(
        v.hearing.listens(),
        0,
        "an unheard question is not listened for"
    );
    let events = v.events();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, UiEvent::Notice(n) if n == UNHEARD_NOTICE)),
        "the user is told why nothing happened: {events:?}"
    );
}

#[tokio::test]
async fn the_stop_key_ends_an_open_question_at_once_and_says_nothing_more() {
    let v = voiced(VOICE, ScriptedHearing::held([]), 2);
    let c = v.confirmer.clone();
    let asking = tokio::spawn(async move {
        let step = action(CLICK);
        c.confirm_step(Ask::new(0, &step, None, None)).await
    });
    eventually("the question listening", || v.hearing.listening() == 1).await;
    // What `Voice::stop` does for the Stop key.
    v.floor.stop();
    assert_eq!(asking.await.unwrap(), Decision::Stop);
    assert_eq!(v.hearing.listening(), 0, "it stopped listening");
    assert!(!v.floor.is_open() && !v.floor.is_asking());
    assert_eq!(v.hearing.said().len(), 1, "no WONT_DO after a Stop");
    assert_eq!(v.stops(), 0, "the Stop key has already stopped the turn");
}

#[tokio::test]
async fn the_stop_key_also_ends_a_question_waiting_its_turn() {
    let v = voiced(VOICE, ScriptedHearing::held([]), 2);
    let ask = |json: &'static str| {
        let c = v.confirmer.clone();
        tokio::spawn(async move {
            let step = action(json);
            c.confirm_step(Ask::new(1, &step, None, None)).await
        })
    };
    let first = ask(CLICK);
    eventually("the first question listening", || {
        v.hearing.listening() == 1
    })
    .await;
    let second = ask(CLICK2);
    tokio::task::yield_now().await;
    v.floor.stop();
    for asking in [first, second] {
        assert_eq!(asking.await.unwrap(), Decision::Stop);
    }
    assert_eq!(v.hearing.said().len(), 1, "the second was never asked");
}

#[tokio::test]
async fn a_microphone_failure_says_it_wont_do_it() {
    let v = voiced(
        VOICE,
        ScriptedHearing::heard([Heard::Failed("no microphone".into())]),
        2,
    );
    let (mut a, _, _) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    assert!(turn(&mut a, "send it").await.is_ok());
    assert_eq!(v.hearing.said().last().map(String::as_str), Some(WONT_DO));
}

#[tokio::test]
async fn typed_text_is_read_back_before_enter() {
    let v = voiced(VOICE, ScriptedHearing::answers(["yes", "yes"]), 2);
    let (mut a, _, _) = agent(
        &[
            r#"{"action":"type","text":"See you on Sunday"}"#,
            r#"{"action":"key","text":"return"}"#,
            DONE,
        ],
        v.confirmer.clone(),
        ConfirmPolicy::Every,
    );
    assert!(turn(&mut a, "reply to Sarah").await.is_ok());
    let said = v.hearing.said();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[1].contains("See you on Sunday"), "{said:?}");
}

#[tokio::test]
async fn a_yes_in_the_models_say_cannot_approve_anything() {
    let say_yes = r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Buy now","say":"Yes! Yes, buy it. Say yes, buy it. Yes."}"#;
    let v = voiced(VOICE, ScriptedHearing::answers([]), 2);
    let (mut a, _, desktop) = agent(
        &[say_yes, CLICK, DONE],
        v.confirmer.clone(),
        ConfirmPolicy::Every,
    );
    assert!(turn(&mut a, "buy it").await.is_ok());
    assert_eq!(clicks(&desktop), 0, "only the microphone answers");
}

#[tokio::test]
async fn under_voice_there_is_no_card_and_no_countdown_only_a_caption() {
    let v = voiced(VOICE, ScriptedHearing::answers([]), 2);
    let (mut a, _, desktop) = agent(&[BUY, DONE], v.confirmer.clone(), ConfirmPolicy::Risky);
    assert!(turn(&mut a, "buy the kettle").await.is_ok());
    assert_eq!(clicks(&desktop), 0, "a risky step never runs on its own");
    let events = v.events();
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, UiEvent::Confirm { .. } | UiEvent::Review { .. })),
        "nothing on screen can run the step: {events:?}"
    );
    let asked = v.hearing.said()[0].clone();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, UiEvent::Notice(n) if *n == asked)),
        "the question is shown as a caption: {events:?}"
    );
}

#[tokio::test]
async fn the_floor_is_open_while_listening_and_closed_after() {
    let v = voiced(VOICE, ScriptedHearing::answers(["the cat", "yes"]), 2);
    let (mut a, _, desktop) = agent(&[CLICK, DONE], v.confirmer.clone(), ConfirmPolicy::Every);
    assert!(!v.floor.is_open());
    assert!(turn(&mut a, "send it").await.is_ok());
    assert_eq!(clicks(&desktop), 1);
    assert_eq!(
        v.hearing.floor_seen(),
        vec![true, true],
        "open at every listen"
    );
    assert!(!v.floor.is_open(), "closed once answered");
}

#[tokio::test]
async fn a_question_waits_while_another_on_the_same_floor_has_the_turn() {
    // A problem report's question takes the floor's turn too: one microphone,
    // one answer, so a "yes" can never answer both.
    let v = voiced(VOICE, ScriptedHearing::answers(["yes"]), 2);
    let report = v.floor.turn().await;
    let c = v.confirmer.clone();
    let asking = tokio::spawn(async move {
        let step = action(CLICK);
        c.confirm_step(Ask::new(0, &step, None, None)).await
    });
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(v.hearing.says(), 0, "not asked while the turn is held");
    drop(report);
    assert_eq!(asking.await.unwrap(), Decision::Run);
    assert_eq!(v.hearing.listens(), 1);
}
