//! Step announcements: their words, which steps get one, and the pacing.

use super::*;
use crate::narrate::Narrator;
use cc_core::event::{AgentEvent, StepPlan};

fn a(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

fn click(message: &str) -> Action {
    let mut c = a(r#"{"action":"click","x":0.52,"y":0.31}"#);
    c.message = Some(message.into());
    c
}

fn line(action: &Action) -> String {
    step_line(action).unwrap_or_else(|| panic!("no line for {action:?}"))
}

#[test]
fn a_click_says_what_it_clicks() {
    assert_eq!(line(&click("Click Reply")), "Clicking Reply.");
    assert_eq!(
        line(&click("Click the Send button.")),
        "Clicking the Send button."
    );
    assert_eq!(
        line(&click("Open the Inbox folder")),
        "Opening the Inbox folder."
    );
    assert_eq!(line(&click("Close the dialog")), "Closing the dialog.");
    assert_eq!(
        line(&click("Select the first email")),
        "Selecting the first email."
    );
    assert_eq!(
        line(&a(r#"{"action":"click","x":0.5,"y":0.5}"#)),
        "Clicking."
    );
}

#[test]
fn typing_never_reads_the_text() {
    let mut t = a(r#"{"action":"type","text":"hunter2 is my password"}"#);
    t.message = Some("Type 'hunter2 is my password' into the box".into());
    let said = line(&t);
    assert!(said.starts_with("Typing"), "{said}");
    assert!(!said.contains("hunter2"), "{said}");
    assert!(!said.contains('\''), "{said}");
    let bare = a(r#"{"action":"type","text":"Dear Sarah, thank you"}"#);
    assert!(!line(&bare).contains("Sarah"));
}

#[test]
fn scrolling_and_keys_say_which_way_and_which_key() {
    assert_eq!(
        line(&a(r#"{"action":"scroll","x":0.5,"y":0.5,"pixels":-400}"#)),
        "Scrolling down."
    );
    assert_eq!(
        line(&a(r#"{"action":"scroll","x":0.5,"y":0.5,"pixels":400}"#)),
        "Scrolling up."
    );
    let mut enter = a(r#"{"action":"key","text":"return"}"#);
    enter.message = Some("Press Enter".into());
    assert_eq!(line(&enter), "Pressing Enter.");
}

#[test]
fn opening_an_app_names_it() {
    let open = a(r#"{"action":"tool","name":"open_app","args":{"name":"Mail"}}"#);
    assert_eq!(line(&open), "Opening Mail.");
}

#[test]
fn never_coordinates_secrets_or_long_text() {
    let said = line(&click("Click at 0.52, 0.31 on the map"));
    assert!(!said.contains("0.52") && !said.contains("0.31"), "{said}");
    let said = line(&click("Click Pay with card 4111 1111 1111 1111"));
    assert!(!said.contains("4111"), "{said}");
    let long = click(&format!("Click {}", "the very long label ".repeat(10)));
    let said = line(&long);
    assert!(said.split_whitespace().count() <= MAX_WORDS + 1, "{said}");
}

#[test]
fn steps_without_a_place_on_screen_are_not_announced() {
    for json in [
        r#"{"action":"done","message":"All done."}"#,
        r#"{"action":"point","x":0.5,"y":0.5,"message":"It's here."}"#,
        r#"{"action":"tool","name":"web_search","args":{"query":"x"}}"#,
        r#"{"action":"look","monitor":2}"#,
    ] {
        assert_eq!(step_line(&a(json)), None, "{json}");
    }
}

fn planned(action: Action) -> AgentEvent {
    planned_as(action, StepPlan::Runs)
}

/// A step the agent said it will ask about, or refuse.
fn planned_as(action: Action, plan: StepPlan) -> AgentEvent {
    AgentEvent::Planned {
        worker: 0,
        action,
        at: None,
        plan,
    }
}

fn start() -> AgentEvent {
    AgentEvent::Started {
        worker: 0,
        prompt: "x".into(),
    }
}

#[test]
fn with_steps_on_each_step_is_announced() {
    let mut n = Narrator::with_steps();
    n.line(&start());
    assert_eq!(
        n.line(&planned(click("Click Reply"))).as_deref(),
        Some("Clicking Reply.")
    );
    let typed = a(r#"{"action":"type","text":"hello"}"#);
    assert!(n.line(&planned(typed)).unwrap().starts_with("Typing"));
    let mut enter = a(r#"{"action":"key","text":"return"}"#);
    enter.message = Some("Press Enter".into());
    assert_eq!(n.line(&planned(enter)).as_deref(), Some("Pressing Enter."));
}

#[test]
fn the_models_say_replaces_the_first_announcement() {
    let mut n = Narrator::with_steps();
    n.line(&start());
    let mut first = click("Click Reply");
    first.say = Some("I'll reply to Sarah.".into());
    assert_eq!(
        n.line(&planned(first)).as_deref(),
        Some("I'll reply to Sarah.")
    );
    assert_eq!(
        n.line(&planned(click("Click Send"))).as_deref(),
        Some("Clicking Send.")
    );
}

#[test]
fn steps_that_are_asked_about_stay_silent() {
    // The agent says which steps it asks about (the question says it).
    let mut n = Narrator::with_steps();
    n.line(&start());
    assert!(n.line(&planned(click("Click Reply"))).is_some());
    let mut send = click("Click Send");
    send.review = Some(true);
    assert_eq!(
        n.line(&planned_as(send, StepPlan::Asked)),
        None,
        "the approval question says it"
    );
    // Whatever the step looks like: the agent's word decides. A step that
    // looks risky but that the agent runs unasked is announced.
    let mut enter = a(r#"{"action":"key","text":"return"}"#);
    enter.message = Some("Press Enter".into());
    assert_eq!(
        n.line(&planned_as(enter, StepPlan::Runs)).as_deref(),
        Some("Pressing Enter."),
        "not asked, so announced"
    );
}

#[test]
fn a_refused_step_is_not_announced() {
    let mut n = Narrator::with_steps();
    n.line(&start());
    let card = a(r#"{"action":"type","text":"[card number]"}"#);
    assert_eq!(
        n.line(&planned_as(card, StepPlan::Refused)),
        None,
        "nothing will be typed"
    );
}

#[test]
fn without_steps_nothing_changes() {
    let mut n = Narrator::default();
    n.line(&start());
    assert_eq!(n.line(&planned(click("Click Reply"))), None);
}

#[test]
fn background_steps_are_never_announced() {
    let mut n = Narrator::with_steps();
    let worker = cc_core::workers::BACKGROUND_BASE;
    n.line(&AgentEvent::Started {
        worker,
        prompt: "x".into(),
    });
    let e = AgentEvent::Planned {
        worker,
        action: click("Click Reply"),
        at: None,
        plan: StepPlan::Runs,
    };
    assert_eq!(n.line(&e), None);
}

#[test]
fn only_the_primary_assistants_steps_are_announced() {
    // An extra assistant shares the screen, but two voices narrating clicks
    // at once would be noise: only the one he is waiting for is heard.
    let mut n = Narrator::with_steps();
    for worker in [1, cc_core::workers::MAX_WORKERS - 1] {
        n.line(&AgentEvent::Started {
            worker,
            prompt: "x".into(),
        });
        let e = AgentEvent::Planned {
            worker,
            action: click("Click Reply"),
            at: None,
            plan: StepPlan::Runs,
        };
        assert_eq!(n.line(&e), None, "worker {worker}");
        assert!(!n.was_step());
    }
    // The model's own `say` for an extra assistant is spoken as before.
    let mut first = click("Click Reply");
    first.say = Some("I'll reply to Sarah.".into());
    let e = AgentEvent::Planned {
        worker: 1,
        action: first,
        at: None,
        plan: StepPlan::Runs,
    };
    assert_eq!(n.line(&e).as_deref(), Some("I'll reply to Sarah."));
    n.line(&start());
    assert_eq!(
        n.line(&planned(click("Click Reply"))).as_deref(),
        Some("Clicking Reply.")
    );
}

#[test]
fn a_fast_run_of_steps_does_not_pile_up() {
    let t0 = Instant::now();
    let ms = |n| t0 + Duration::from_millis(n);
    let mut p = StepPacer::default();
    assert!(p.admit(t0, false));
    assert!(!p.admit(ms(400), false), "too soon after the last");
    assert!(!p.admit(ms(2_000), true), "the voice is still talking");
    assert!(p.admit(ms(2_100), false));
    assert!(!p.admit(ms(3_000), false));
    assert!(p.admit(ms(3_700), false));
}
