//! Tests for the spoken question builders.

use super::*;
use crate::session::approve::{Answer, interpret_for, step_verbs};

fn a(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

fn click(message: &str) -> Action {
    let mut c = a(r#"{"action":"click","x":0.9,"y":0.9}"#);
    c.message = Some(message.into());
    c
}

fn spoken(q: &str) {
    assert!(q.trim_end().ends_with('?'), "not a question: {q:?}");
    assert!(!q.contains('%'), "reads out coordinates: {q:?}");
}

#[test]
fn fixed_lines_are_the_specs() {
    assert_eq!(
        NOT_CAUGHT,
        "Sorry, I didn't catch that. Please say yes or no."
    );
    assert_eq!(WONT_DO, "Okay, I won't do that.");
    assert_eq!(
        reveal_question("Signal"),
        "Signal is hidden. Should I show it until we're done?"
    );
}

#[test]
fn background_wording_is_unchanged() {
    let mut s = Action::done("Click Submit.");
    assert_eq!(
        background_question(&s),
        "Your background task is ready to go on: Click Submit. Should I go ahead?"
    );
    s.say = Some("The form is filled in. Want me to send it?".into());
    assert_eq!(
        background_question(&s),
        "The form is filled in. Want me to send it?"
    );
    assert_eq!(
        background_question(&Action::default()),
        "Your background task needs your OK for its next step. Should I go ahead?"
    );
}

#[test]
fn the_steps_own_question_comes_first() {
    let mut c = click("Click Send");
    c.say = Some("Should I send the email to Sarah, subject 'Sunday dinner'?".into());
    let want = "Should I send the email to Sarah, subject 'Sunday dinner'?";
    assert_eq!(confirm_question(&c, None, Risk::Normal), want);
    assert_eq!(review_question(&c, None, "Click Send", Risk::Normal), want);
    assert_eq!(confirm_question(&c, None, Risk::High), want);
}

#[test]
fn a_say_that_is_not_a_question_gets_one() {
    let mut c = click("Click Send");
    c.say = Some("Sending the email to Sarah.".into());
    let q = confirm_question(&c, None, Risk::Normal);
    assert!(q.starts_with("Sending the email to Sarah."), "{q}");
    spoken(&q);
}

#[test]
fn built_questions_name_the_step() {
    let q = confirm_question(&click("Click Send"), None, Risk::Normal);
    assert!(q.to_lowercase().contains("click send"), "{q}");
    spoken(&q);
    // Without a message there is still a question, but no coordinates.
    let bare = a(r#"{"action":"click","x":0.25,"y":0.5}"#);
    spoken(&confirm_question(&bare, None, Risk::Normal));
    let key = a(r#"{"action":"key","text":"ctrl+s"}"#);
    spoken(&confirm_question(&key, None, Risk::Normal));
}

#[test]
fn a_review_says_why() {
    let q = review_question(
        &a(r#"{"action":"key","text":"shift+Delete"}"#),
        None,
        "Permanently delete (skips the trash).",
        Risk::High,
    );
    assert!(q.contains("Permanently delete"), "{q}");
    spoken(&q);
}

#[test]
fn payments_say_the_amount_and_the_shop() {
    let q = confirm_question(&click("Pay £42.50 to Tesco"), None, Risk::High);
    assert!(q.contains("£42.50") && q.contains("Tesco"), "{q}");
    spoken(&q);
}

#[test]
fn typed_text_is_read_back_before_it_is_submitted() {
    let typed = a(r#"{"action":"type","text":"Dear Sam, see you on Sunday."}"#);
    let enter = a(r#"{"action":"key","text":"return"}"#);
    let q = confirm_question(&enter, Some(&typed), Risk::Normal);
    assert!(q.contains("Dear Sam, see you on Sunday."), "{q}");
    spoken(&q);
    let r = review_question(
        &enter,
        Some(&typed),
        "Pressing Enter will submit what was just typed.",
        Risk::Normal,
    );
    assert!(r.contains("Dear Sam, see you on Sunday."), "{r}");
    spoken(&r);
    // The typing step itself reads its text too.
    let t = confirm_question(&typed, None, Risk::Normal);
    assert!(t.contains("Dear Sam"), "{t}");
    spoken(&t);
}

#[test]
fn read_back_cuts_long_text_in_whole_words() {
    assert_eq!(
        read_back("Dear Sam, see you Sunday."),
        "Dear Sam, see you Sunday."
    );
    assert_eq!(read_back("one\ntwo\t three"), "one two three");
    let long = vec!["alpha"; 50].join(" ");
    let out = read_back(&long);
    let said = out.matches("alpha").count();
    assert!((30..50).contains(&said), "{out}");
    let head = out.split('…').next().unwrap().trim_end();
    assert!(head.chars().count() <= 200, "{out}");
    assert!(
        out.ends_with(&format!("…and {} more words", 50 - said)),
        "{out}"
    );
    // One word left over is singular.
    let one_more = format!("{} tail", "x".repeat(199));
    assert!(
        read_back(&one_more).ends_with("…and 1 more word"),
        "{}",
        read_back(&one_more)
    );
}

#[test]
fn secrets_are_never_read_out() {
    let card = "4111 1111 1111 1111";
    let out = read_back(card);
    assert!(!out.is_empty() && !out.contains("4111"), "{out}");
    let typed = a(&format!(r#"{{"action":"type","text":"{card}"}}"#));
    let enter = a(r#"{"action":"key","text":"return"}"#);
    for q in [
        confirm_question(&typed, None, Risk::Normal),
        confirm_question(&enter, Some(&typed), Risk::Normal),
    ] {
        assert!(!q.contains("4111") && !q.contains("1111"), "{q}");
        spoken(&q);
    }
    let mut c = click(&format!("Type {card} into the box"));
    c.say = Some(format!("Should I enter {card}?"));
    let q = confirm_question(&c, None, Risk::High);
    assert!(!q.contains("1111"), "{q}");
    spoken(&q);
}

#[test]
fn the_extra_question_names_the_verb() {
    assert_eq!(
        explicit_question(&click("Place order"), None),
        "To be sure: should I buy it? Say 'yes, buy it'."
    );
    for (step, verb) in [
        (click("Place order"), "buy"),
        (click("Complete purchase"), "buy"),
        (click("Pay £42.50 to Tesco"), "pay"),
        (click("Send £50 to Bob"), "send"),
        (click("Empty the trash"), "delete"),
        (a(r#"{"action":"key","text":"shift+Delete"}"#), "delete"),
        (click("Install AnyDesk"), "install"),
        (click("Allow remote access"), "allow"),
    ] {
        assert_eq!(step_verb(&step, None), verb, "{}", step.summary());
        assert_eq!(
            explicit_question(&step, None),
            format!("To be sure: should I {verb} it? Say 'yes, {verb} it'.")
        );
    }
    assert_eq!(step_verb(&click("Click the blue button"), None), "continue");
}

#[test]
fn the_phrase_it_asks_for_is_accepted_at_high_risk() {
    for m in [
        "Place order",
        "Pay £42.50 to Tesco",
        "Send £50 to Bob",
        "Empty the trash",
        "Install AnyDesk",
        "Allow remote access",
        "Click the blue button",
    ] {
        let step = click(m);
        let phrase = format!("yes, {} it", step_verb(&step, None));
        let verbs = step_verbs(&step, None);
        // A High step always has a danger verb; "continue" is for Normal steps.
        let level = crate::action::risk::risk_level(&step, None);
        assert_eq!(level == Risk::High, step_verb(&step, None) != "continue");
        assert_eq!(
            interpret_for(&phrase, level, &verbs),
            Answer::Run,
            "{phrase}"
        );
    }
}
