//! Tests for answers matched to the step being asked about ([`super::interpret_for`],
//! [`super::step_verbs`]), short objects, unfinished answers and everyday
//! phrasings.

use super::{Answer, interpret, interpret_for, needs_explicit_yes_for, step_verbs};
use crate::action::Action;
use crate::action::risk::{Risk, risk_level};

fn click(message: &str) -> Action {
    let mut c: Action = serde_json::from_str(r#"{"action":"click","x":0.5,"y":0.5}"#).unwrap();
    c.message = Some(message.into());
    c
}

/// What `answer` means for the step `step` (its own level and verbs).
fn for_step(step: &Action, answer: &str) -> Answer {
    interpret_for(answer, risk_level(step, None), &step_verbs(step, None))
}

fn all(step: &Action, want: Answer, answers: &[&str]) {
    for t in answers {
        assert_eq!(for_step(step, t), want, "{t:?} for {}", step.summary());
    }
}

#[test]
fn a_verb_for_another_action_never_approves_a_purchase() {
    let buy = click("Buy now");
    assert_eq!(risk_level(&buy, None), Risk::High);
    all(
        &buy,
        Answer::Unclear,
        &[
            "yes, show it",
            "yes, open it",
            "okay, remove it",
            "yes, delete it",
            "yes, send it",
            "yes, install it",
        ],
    );
    all(
        &buy,
        Answer::Run,
        &[
            "yes, buy it",
            "okay, buy it",
            "yes buy that",
            "yes, buy them all",
        ],
    );
    // A neutral word ("continue", "confirm") does not show the user heard what
    // the step does, so at High risk it is asked again with the step's verb.
    for t in ["yes, continue", "yes, confirm", "okay, approve it"] {
        assert_eq!(for_step(&buy, t), Answer::Unclear, "{t:?}");
        assert!(
            needs_explicit_yes_for(t, Risk::High, &step_verbs(&buy, None)),
            "{t:?}"
        );
    }
}

#[test]
fn a_verb_for_another_action_never_approves_a_normal_step() {
    let send = click("Send this email to Bob");
    assert_eq!(risk_level(&send, None), Risk::Normal);
    all(
        &send,
        Answer::Unclear,
        &["delete it", "remove it", "show it", "open it", "buy it"],
    );
    all(
        &send,
        Answer::Run,
        &["send it", "yes, send it", "yes", "confirm"],
    );
}

#[test]
fn without_the_step_only_neutral_action_words_count() {
    // `interpret` does not know the step, so no specific verb approves anything.
    for level in [Risk::Normal, Risk::High] {
        for t in ["yes, show it", "yes, buy it", "send it", "delete it"] {
            assert_eq!(interpret(t, level), Answer::Unclear, "{t:?} at {level:?}");
        }
    }
    // At High the generic form never runs: no verb is known to be the step's own.
    for t in [
        "yes, continue",
        "yes, confirm",
        "yes, buy it",
        "yes, go ahead",
    ] {
        assert_eq!(interpret(t, Risk::High), Answer::Unclear, "{t:?}");
    }
    assert_eq!(interpret("yes, continue", Risk::Normal), Answer::Run);
    assert_eq!(interpret("yes", Risk::Normal), Answer::Run);
}

#[test]
fn the_step_names_its_own_verbs() {
    let verbs = |m: &str| step_verbs(&click(m), None);
    assert!(verbs("Place order").contains(&"buy"));
    assert!(verbs("Pay £42.50 to Tesco").contains(&"pay"));
    assert!(verbs("Click Send").contains(&"send"));
    assert!(verbs("Empty the trash").contains(&"delete"));
    assert!(!verbs("Buy now").contains(&"show"));
    assert!(!verbs("Buy now").contains(&"delete"));
    let typing: Action = serde_json::from_str(r#"{"action":"type","text":"hi"}"#).unwrap();
    assert!(step_verbs(&typing, None).contains(&"type"));
    let enter: Action = serde_json::from_str(r#"{"action":"key","text":"return"}"#).unwrap();
    assert!(step_verbs(&enter, Some(&typing)).contains(&"send"));
    // Every step accepts the verb its extra question asks for.
    for m in [
        "Place order",
        "Install AnyDesk",
        "Allow remote access",
        "Click the blue button",
    ] {
        let step = click(m);
        let verb = crate::session::question::step_verb(&step, None);
        assert!(step_verbs(&step, None).contains(&verb), "{m}: {verb}");
    }
}

#[test]
fn a_changed_object_is_not_a_yes() {
    let buy = click("Buy now");
    all(
        &buy,
        Answer::Unclear,
        &[
            "yes, buy the cheaper one",
            "yes, buy a different one",
            "okay buy a smaller size",
            "yes buy the farm",
        ],
    );
    let pay = click("Pay £42.50 to Tesco");
    all(
        &pay,
        Answer::Unclear,
        &[
            "yes, pay the minimum",
            "yes, pay the other bill",
            "okay, pay the man",
        ],
    );
    let order = click("Place order");
    all(&order, Answer::Unclear, &["yes, order the pizza"]);
    let open = click("Open the folder");
    all(&open, Answer::Unclear, &["yes, open the door"]);
    // At High only "it", "them" or "that" may follow the verb.
    all(&buy, Answer::Unclear, &["yes, buy the email"]);
    // At Normal a determiner may take one known noun.
    let send = click("Send the email");
    all(
        &send,
        Answer::Run,
        &["yes, send the email", "send the message"],
    );
    all(
        &send,
        Answer::Unclear,
        &["yes, send the other email", "send the letter bomb"],
    );
}

#[test]
fn an_unfinished_answer_is_not_a_yes() {
    let send = click("Send the email to Bob");
    for t in [
        "yes and",
        "yes and...",
        "okay then and",
        "yes, then",
        "yes and please",
    ] {
        assert_eq!(for_step(&send, t), Answer::Unclear, "{t:?}");
        assert!(
            !needs_explicit_yes_for(t, Risk::High, &["send"]),
            "{t:?} must not be re-asked as a yes"
        );
    }
    assert_eq!(for_step(&send, "yes and send it"), Answer::Run);
    assert_eq!(for_step(&send, "yes please"), Answer::Run);
    assert_eq!(for_step(&send, "yes, thanks"), Answer::Run);
}

#[test]
fn everyday_confirmations_are_understood() {
    let send = click("Send the email to Bob");
    all(
        &send,
        Answer::Run,
        &[
            "yes, that's fine",
            "that's fine",
            "that's ok",
            "fine",
            "yes I do",
            "yes I'm sure",
            "sure thing",
            "yes sir",
            "yes dear",
            "mm hmm",
            "mhm",
            "uh huh",
            "uh-huh",
            "yes I want to send it",
        ],
    );
    let pay = click("Pay £42.50 to Tesco");
    all(&pay, Answer::Run, &["yes pay for it", "yes, pay it"]);
    let delete = click("Delete all 40 photos");
    all(
        &delete,
        Answer::Run,
        &["yes delete them all", "yes, delete them"],
    );
    // "uh huh" and "mm hmm" are a yes, but not an explicit one.
    for t in ["mm hmm", "uh huh", "sure thing"] {
        assert_ne!(for_step(&pay, t), Answer::Run, "{t:?}");
    }
    // A new recipient changes the step: asked again, never Run.
    all(&send, Answer::Unclear, &["yes send it to John"]);
}

#[test]
fn everyday_refusals_are_a_no() {
    for t in [
        "nay",
        "uh uh",
        "uh-uh",
        "nuh uh",
        "yes cant",
        "yes wont",
        "yes isnt",
        "yes didnt",
        "doesnt",
        "sure don t",
        "can t",
        "decline",
        "pause",
        "leave it",
        "leave it for now",
        "I'll pass",
        "no, leave it",
        "let's leave it",
    ] {
        for level in [Risk::Normal, Risk::High] {
            assert_eq!(
                interpret_for(t, level, &["send"]),
                Answer::Skip,
                "{t:?} at {level:?}"
            );
        }
    }
    // "uh huh?" is a question, not a no and not a yes.
    assert_eq!(
        interpret_for("uh huh?", Risk::Normal, &["send"]),
        Answer::Unclear
    );
    assert_eq!(interpret_for("hmm", Risk::Normal, &["send"]), Answer::Skip);
}
