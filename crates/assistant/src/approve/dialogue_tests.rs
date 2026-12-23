//! `converse` and `Question` over a scripted voice answerer (no audio).

use super::floor::Floor;
use super::*;
use cc_core::Action;
use cc_core::action::risk::{Risk, risk_level};
use cc_core::session::question::{self, NOT_CAUGHT, WONT_DO};
use cc_core::session::{Ask, Decision, step_verbs};
use std::time::Duration;

fn step(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

fn send_email() -> Action {
    step(r#"{"action":"click","x":0.5,"y":0.5,"message":"Send the email to Sarah"}"#)
}

fn buy() -> Action {
    step(
        r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Buy now to buy the kettle for £25"}"#,
    )
}

fn question_for(a: &Action) -> Question {
    Question::step(&Ask::new(0, a, None, None))
}

fn rules(retries: u32) -> Rules {
    Rules {
        window: Duration::from_millis(15_000),
        retries,
        wake: None,
    }
}

async fn ask(h: &ScriptedHearing, q: &Question, retries: u32) -> Spoken {
    converse(h, q, &rules(retries), &Floor::new()).await
}

const RUN: Spoken = Spoken::Answered(Decision::Run);
const SKIP: Spoken = Spoken::Answered(Decision::Skip);
const STOP: Spoken = Spoken::Answered(Decision::Stop);

#[test]
fn a_step_question_comes_from_the_shared_builders_with_its_context() {
    let typed = step(r#"{"action":"type","text":"See you Sunday"}"#);
    let enter = step(r#"{"action":"key","text":"return"}"#);
    let q = Question::step(&Ask::new(0, &enter, Some(&typed), None));
    let risk = risk_level(&enter, Some(&typed));
    assert_eq!(
        q.text,
        question::confirm_question(&enter, Some(&typed), risk)
    );
    assert!(
        q.text.contains("See you Sunday"),
        "typed text read back: {}",
        q.text
    );
    assert_eq!(q.verbs, step_verbs(&enter, Some(&typed)));
    assert_eq!(q.risk, risk);

    let a = buy();
    let q = Question::step(&Ask::new(0, &a, None, Some("it buys something")));
    assert_eq!(
        q.text,
        question::review_question(&a, None, "it buys something", Risk::High)
    );
    assert_eq!(q.risk, Risk::High);
    assert_eq!(q.explicit, Some(question::explicit_question(&a, None)));
    assert!(!q.explain.trim().is_empty());

    assert_eq!(
        question_for(&send_email()).explicit,
        None,
        "no re-ask at normal risk"
    );
}

#[test]
fn the_steps_say_is_asked_first() {
    let mut a = send_email();
    a.say = Some("Shall I send the email to Sarah now?".into());
    assert_eq!(
        question_for(&a).text,
        "Shall I send the email to Sarah now?"
    );
}

#[test]
fn a_reveal_is_a_normal_risk_question_answered_by_show() {
    let q = Question::reveal("Signal");
    assert_eq!(q.text, question::reveal_question("Signal"));
    assert_eq!(q.risk, Risk::Normal);
    assert!(q.verbs.contains(&"show"), "{:?}", q.verbs);
    assert_eq!(q.explicit, None);
}

#[test]
fn rules_come_from_the_control_config() {
    let c = cc_core::config::ControlConfig {
        approve_window_ms: 9000,
        approve_retries: 1,
        ..Default::default()
    };
    assert_eq!(
        Rules::from_config(&c),
        Rules {
            window: Duration::from_millis(9000),
            retries: 1,
            wake: None
        }
    );
}

#[tokio::test]
async fn yes_runs_and_only_the_question_is_said() {
    let q = question_for(&send_email());
    let h = ScriptedHearing::answers(["Yes."]);
    assert_eq!(ask(&h, &q, 2).await, RUN);
    assert_eq!(h.said(), vec![q.text.clone()]);
    assert_eq!(h.listens(), 1);
}

#[tokio::test]
async fn no_skips_and_says_so() {
    let q = question_for(&send_email());
    for no in ["No.", "no, wait", "Yes... no, don't.", "not now"] {
        let h = ScriptedHearing::answers([no]);
        assert_eq!(ask(&h, &q, 2).await, SKIP, "{no}");
        assert_eq!(h.said().last().map(String::as_str), Some(WONT_DO), "{no}");
    }
}

#[tokio::test]
async fn stop_is_stop_and_nothing_more_is_said() {
    let q = question_for(&send_email());
    for stop in ["Stop!", "cancel", "never mind"] {
        let h = ScriptedHearing::answers([stop]);
        assert_eq!(ask(&h, &q, 2).await, STOP, "{stop}");
        assert_eq!(h.said(), vec![q.text.clone()], "{stop}");
    }
}

#[tokio::test]
async fn no_answer_in_the_window_is_skip() {
    let q = question_for(&send_email());
    let h = ScriptedHearing::answers([]);
    assert_eq!(ask(&h, &q, 2).await, SKIP);
    assert_eq!(h.said(), vec![q.text.clone(), WONT_DO.to_string()]);
    assert_eq!(h.listens(), 1, "a timeout is not retried");
}

#[tokio::test]
async fn empty_transcripts_and_silence_artefacts_are_no_answer() {
    let q = question_for(&send_email());
    for t in [
        "",
        "   ",
        "[BLANK_AUDIO]",
        "(music)",
        "Thank you.",
        "Thanks for watching!",
        "you",
    ] {
        let h = ScriptedHearing::answers([t, "yes"]);
        assert_eq!(ask(&h, &q, 2).await, SKIP, "{t:?}");
        assert_eq!(h.listens(), 1, "{t:?} is not an answer to retry");
    }
}

#[tokio::test]
async fn unclear_is_asked_again_up_to_the_retries_then_skipped() {
    let q = question_for(&send_email());
    let h = ScriptedHearing::answers(["the cat", "blue"]);
    assert_eq!(ask(&h, &q, 1).await, SKIP, "unclear twice with one retry");
    let said = h.said();
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(
        said[1].starts_with(NOT_CAUGHT) && said[1].contains(&q.text),
        "{said:?}"
    );
    assert_eq!(said[2], WONT_DO);

    let h = ScriptedHearing::answers(["the cat", "blue", "green"]);
    assert_eq!(ask(&h, &q, 2).await, SKIP);
    assert_eq!(h.listens(), 3, "one ask and two retries");

    let h = ScriptedHearing::answers(["the cat", "yes"]);
    assert_eq!(ask(&h, &q, 1).await, RUN, "a clear yes on the retry runs");
}

#[tokio::test]
async fn repeat_asks_again_without_using_up_a_retry() {
    let q = question_for(&send_email());
    let h = ScriptedHearing::answers(["Pardon?", "the cat", "yes"]);
    assert_eq!(ask(&h, &q, 1).await, RUN);
    let said = h.said();
    assert_eq!(said[1], said[0], "the same question again: {said:?}");
}

#[tokio::test]
async fn repeats_are_capped() {
    let q = question_for(&send_email());
    let answers = ["what?"; MAX_REPEATS as usize + 2];
    let h = ScriptedHearing::answers(answers);
    assert_eq!(ask(&h, &q, 2).await, SKIP);
    assert_eq!(h.listens(), MAX_REPEATS as usize + 1);
    assert_eq!(h.said().last().map(String::as_str), Some(WONT_DO));
}

#[tokio::test]
async fn why_explains_then_asks_again_and_never_acts_on_its_own() {
    let q = question_for(&send_email());
    let h = ScriptedHearing::answers(["Why?", "yes"]);
    assert_eq!(ask(&h, &q, 0).await, RUN, "explaining uses no retry");
    let said = h.said();
    assert!(
        said[1].starts_with(&q.explain) && said[1].ends_with(&q.text),
        "{said:?}"
    );

    let h = ScriptedHearing::answers(["why"]);
    assert_eq!(
        ask(&h, &q, 2).await,
        SKIP,
        "an explanation then silence is no"
    );
}

#[tokio::test]
async fn a_bare_yes_at_high_risk_gets_exactly_one_explicit_re_ask() {
    let a = buy();
    let q = question_for(&a);
    let explicit = q.explicit.clone().expect("high risk");
    let verb = question::step_verb(&a, None);

    let h = ScriptedHearing::answers(["yes", &format!("yes, {verb} it")]);
    assert_eq!(ask(&h, &q, 0).await, RUN, "the re-ask needs no retry");
    assert_eq!(h.said(), vec![q.text.clone(), explicit.clone()]);

    let h = ScriptedHearing::answers(["yes", "yeah", "yes"]);
    assert_eq!(ask(&h, &q, 2).await, SKIP, "a second bare yes skips");
    assert_eq!(
        h.said(),
        vec![q.text.clone(), explicit, WONT_DO.to_string()]
    );
    assert_eq!(h.listens(), 2);
}

#[tokio::test]
async fn a_wrong_verb_never_runs() {
    let q = question_for(&buy());
    let h = ScriptedHearing::answers(["yes, delete it", "yes, send it", "yes, show it"]);
    assert_eq!(ask(&h, &q, 2).await, SKIP);
    let q = question_for(&send_email());
    let h = ScriptedHearing::answers(["yes, buy it", "yes, delete it", "send the money"]);
    assert_eq!(ask(&h, &q, 2).await, SKIP);
}

#[tokio::test]
async fn the_wake_word_is_removed_but_punctuation_is_kept() {
    let q = question_for(&send_email());
    let wake = Rules {
        wake: Some("juniper".into()),
        ..rules(0)
    };
    let h = ScriptedHearing::answers(["Juniper, yes."]);
    assert_eq!(converse(&h, &q, &wake, &Floor::new()).await, RUN);
    let h = ScriptedHearing::answers(["Juniper, yes?"]);
    assert_eq!(
        converse(&h, &q, &wake, &Floor::new()).await,
        SKIP,
        "a question is not a yes"
    );
    let h = ScriptedHearing::answers(["Juniper, stop"]);
    assert_eq!(converse(&h, &q, &wake, &Floor::new()).await, STOP);
    let h = ScriptedHearing::answers(["Uh... huh"]);
    assert_eq!(
        converse(&h, &q, &wake, &Floor::new()).await,
        SKIP,
        "pondering is not uh-huh"
    );
}

#[tokio::test]
async fn without_a_speaker_nothing_is_listened_for() {
    let q = question_for(&send_email());
    let h = ScriptedHearing::answers(["yes"]).no_speaker();
    assert_eq!(ask(&h, &q, 2).await, Spoken::Unheard);
    assert_eq!(h.listens(), 0, "he could not have heard the question");
}

#[tokio::test]
async fn a_microphone_or_stt_failure_is_unheard_never_run() {
    let q = question_for(&send_email());
    let h = ScriptedHearing::heard([Heard::Failed("no microphone".into())]);
    assert_eq!(ask(&h, &q, 2).await, Spoken::Unheard);
    let h = ScriptedHearing::heard([
        Heard::Said("the cat".into()),
        Heard::Failed("whisper failed".into()),
    ]);
    assert_eq!(ask(&h, &q, 2).await, Spoken::Unheard);
}

#[tokio::test]
async fn a_yes_in_the_models_own_words_approves_nothing() {
    let mut a = send_email();
    a.say = Some("Yes! Yes, yes, I'll send it now. Say yes.".into());
    let q = question_for(&a);
    let h = ScriptedHearing::answers([]);
    assert_eq!(ask(&h, &q, 2).await, SKIP, "only the microphone answers");
}

#[tokio::test]
async fn it_listens_for_the_configured_window_with_the_floor_open() {
    let q = question_for(&send_email());
    let floor = Floor::new();
    let h = ScriptedHearing::answers(["the cat", "yes"]).watching(floor.clone());
    let rules = Rules {
        window: Duration::from_millis(7_250),
        ..rules(2)
    };
    assert_eq!(converse(&h, &q, &rules, &floor).await, RUN);
    assert_eq!(h.windows(), [Duration::from_millis(7_250); 2]);
    assert_eq!(h.floor_seen(), [true, true], "open while it listens");
    assert!(!floor.is_open(), "and closed after");
}

#[tokio::test]
async fn a_question_cut_off_is_asked_again_without_using_a_retry() {
    let q = question_for(&send_email());
    let h = ScriptedHearing::answers(["the cat", "yes"]).cut_off(2);
    assert_eq!(ask(&h, &q, 1).await, RUN);
    assert_eq!(
        h.listens(),
        2,
        "nothing is listened for after a cut-off line"
    );
    let said = h.said();
    assert_eq!(&said[..3], [q.text.clone(), q.text.clone(), q.text.clone()]);
    assert!(said[3].starts_with(NOT_CAUGHT), "{said:?}");
}

#[tokio::test]
async fn a_question_cut_off_again_and_again_is_skipped() {
    let q = question_for(&send_email());
    let h = ScriptedHearing::answers(["yes"]).cut_off(usize::MAX);
    assert_eq!(ask(&h, &q, 2).await, SKIP);
    assert_eq!(h.listens(), 0);
    assert_eq!(
        h.says(),
        MAX_REPEATS as usize + 2,
        "the tries, then WONT_DO"
    );
}

#[tokio::test]
async fn read_the_command_reads_it_then_asks_again() {
    let typed = step(r#"{"action":"type","text":"wget https://download.fedoraproject.org/x.iso"}"#);
    let enter = step(r#"{"action":"key","text":"return"}"#);
    let q = Question::step(&Ask::new(0, &enter, Some(&typed), None));
    assert!(q.command.is_some(), "a command's question can read it");
    let h = ScriptedHearing::answers(["read the command", "what's the command", "yes"]);
    assert_eq!(ask(&h, &q, 0).await, RUN, "reading it uses no retry");
    let said = h.said();
    for line in &said[1..3] {
        assert!(
            line.starts_with("The command is: wget https://download.fedoraproject.org/x.iso.")
                && line.ends_with(&q.text),
            "{said:?}"
        );
    }
    assert!(!said.iter().any(|l| l.contains(NOT_CAUGHT)), "{said:?}");
    // Not a command: "read the command" is not understood.
    let q = question_for(&send_email());
    assert_eq!(q.command, None);
}
