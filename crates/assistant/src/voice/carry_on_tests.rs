//! The carry-on window's decisions (`carry_on.rs`), on a passed-in clock.

use super::*;
use cc_core::action::Rect;
use cc_core::{Action, ActionKind, StepPlan};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn sent(at: Instant) -> CarryOn {
    let mut c = CarryOn::new(ms(5000));
    c.sent("open my email", at);
    c
}

#[test]
fn speech_soon_after_a_command_carries_on() {
    let t0 = Instant::now();
    let mut c = sent(t0);
    assert!(c.is_open(t0 + ms(1500)));
    assert!(c.begin(t0 + ms(1500)));
    assert_eq!(
        c.end(t0 + ms(4000)),
        Ending::Join {
            earlier: "open my email".into(),
            ago: ms(4000)
        }
    );
    // Once only.
    assert!(!c.is_open(t0 + ms(4100)));
    assert_eq!(c.end(t0 + ms(4200)), Ending::Drop);
}

#[test]
fn noise_leaves_the_window_as_it_was() {
    let t0 = Instant::now();
    let mut c = sent(t0);
    assert!(c.begin(t0 + ms(1000)));
    c.release();
    assert!(c.is_open(t0 + ms(2000)), "he may still go on");
    assert!(!c.is_open(t0 + ms(5001)), "to its own end");
    assert!(c.begin(t0 + ms(3000)));
    assert!(
        matches!(c.end(t0 + ms(4000)), Ending::Join { earlier, .. } if earlier == "open my email")
    );
}

#[test]
fn the_window_ends() {
    let t0 = Instant::now();
    let mut c = sent(t0);
    assert!(!c.is_open(t0 + ms(5001)));
    assert!(!c.begin(t0 + ms(5001)));
    assert_eq!(c.end(t0 + ms(6000)), Ending::Drop);
}

#[test]
fn speech_begun_in_time_is_held_past_the_end() {
    // He started at 4.9 s and talked for 3 s more.
    let t0 = Instant::now();
    let mut c = sent(t0);
    assert!(c.begin(t0 + ms(4900)));
    assert!(matches!(c.end(t0 + ms(8000)), Ending::Join { .. }));
}

#[test]
fn off_never_opens() {
    let t0 = Instant::now();
    let mut c = CarryOn::new(Duration::ZERO);
    c.sent("open my email", t0);
    assert!(!c.is_open(t0));
    assert!(!c.begin(t0 + ms(10)));
}

#[test]
fn nothing_sent_nothing_open() {
    let t0 = Instant::now();
    let mut c = CarryOn::new(ms(5000));
    assert!(!c.is_open(t0));
    assert_eq!(c.end(t0), Ending::Drop);
}

#[test]
fn closed_by_the_turn_acting_even_while_he_talks() {
    let t0 = Instant::now();
    let mut c = sent(t0);
    c.close(Closed::Acted);
    assert!(!c.is_open(t0 + ms(100)));
    // Closed in the middle of his recording: a note for the running turn.
    let mut c = sent(t0);
    assert!(c.begin(t0 + ms(500)));
    c.close(Closed::Acted);
    assert_eq!(c.end(t0 + ms(2000)), Ending::Steer);
}

#[test]
fn closed_by_the_answer_his_words_go_nowhere() {
    // The turn answered while he talked: never a new command without the
    // wake word, even after it acted first.
    let t0 = Instant::now();
    let mut c = sent(t0);
    assert!(c.begin(t0 + ms(500)));
    c.close(Closed::Acted);
    c.close(Closed::Over);
    c.close(Closed::Acted);
    assert_eq!(c.end(t0 + ms(2000)), Ending::Drop);
}

#[test]
fn a_joined_request_can_be_carried_on_again() {
    let t0 = Instant::now();
    let mut c = sent(t0);
    assert!(c.begin(t0 + ms(1000)));
    assert!(matches!(c.end(t0 + ms(2000)), Ending::Join { .. }));
    c.carried("open my email from Bob", t0 + ms(2000));
    assert!(c.begin(t0 + ms(3000)));
    assert_eq!(
        c.end(t0 + ms(4000)),
        Ending::Join {
            earlier: "open my email from Bob".into(),
            ago: ms(2000)
        }
    );
    c.carried("open my email from Bob about lunch", t0 + ms(4000));
    assert!(c.is_open(t0 + ms(4500)));
    // The third time it is not opened again.
    c.carried("…and the rest", t0 + ms(5000));
    assert!(!c.is_open(t0 + ms(5500)));
    // A new command starts the count again.
    c.sent("what time is it", t0 + ms(6000));
    assert!(c.is_open(t0 + ms(6500)));
}

#[test]
fn the_replaced_turns_last_events_leave_the_new_window_open() {
    let t0 = Instant::now();
    let mut c = sent(t0);
    c.carried("open my email from Bob", t0 + ms(2000));
    // The stopped turn still ends: not the joined one acting or answering.
    c.saw(&AgentEvent::ReplyAbandoned { worker: 0 });
    c.saw(&AgentEvent::Finished { worker: 0 });
    assert!(c.is_open(t0 + ms(2500)));
    // Once the joined turn started, its own events close it.
    c.saw(&AgentEvent::Started {
        worker: 0,
        prompt: "open my email from Bob".into(),
    });
    assert!(c.is_open(t0 + ms(2600)));
    c.saw(&planned(0, ActionKind::Click));
    assert!(!c.is_open(t0 + ms(2700)));
}

#[test]
fn a_cue_is_not_him() {
    // The heard and working tones play just after a command is sent.
    let t0 = Instant::now();
    let mut c = sent(t0);
    c.cue_until(t0 + ms(400));
    assert!(!c.is_open(t0 + ms(300)));
    assert!(!c.begin(t0 + ms(300)));
    // After the cue, he still can.
    assert!(c.is_open(t0 + ms(600)));
    assert!(c.begin(t0 + ms(600)));
}

#[test]
fn a_newer_command_replaces_the_older() {
    let t0 = Instant::now();
    let mut c = sent(t0);
    c.sent("what time is it", t0 + ms(3000));
    assert!(c.begin(t0 + ms(7000)), "the window runs from the newer one");
    assert!(
        matches!(c.end(t0 + ms(8000)), Ending::Join { earlier, .. } if earlier == "what time is it")
    );
}

fn planned(worker: usize, kind: ActionKind) -> AgentEvent {
    AgentEvent::Planned {
        worker,
        action: Action {
            action: kind,
            ..Action::done("")
        },
        at: None,
        plan: StepPlan::Runs,
    }
}

#[test]
fn the_turn_doing_or_saying_anything_closes_it() {
    let acting = [
        planned(0, ActionKind::Click),
        planned(0, ActionKind::Type),
        planned(0, ActionKind::Key),
        planned(0, ActionKind::Scroll),
        planned(0, ActionKind::Tool),
        AgentEvent::Executed {
            worker: 0,
            action: Action::done(""),
        },
        AgentEvent::ToolOutput {
            worker: 0,
            name: "open_app".into(),
            message: String::new(),
            files: Vec::new(),
        },
    ];
    for e in acting {
        assert_eq!(closes(&e), Some(Closed::Acted), "{e:?}");
    }
    for e in [
        planned(0, ActionKind::Done),
        planned(0, ActionKind::Highlight),
        planned(0, ActionKind::Point),
        AgentEvent::Highlight {
            worker: 0,
            rect: Rect {
                x: 0.1,
                y: 0.1,
                width: 0.2,
                height: 0.2,
            },
            message: String::new(),
        },
        AgentEvent::ReplyDelta {
            worker: 0,
            text: "Your".into(),
        },
        AgentEvent::Reply {
            worker: 0,
            text: "Done.".into(),
        },
        AgentEvent::Error {
            worker: 0,
            message: "down".into(),
        },
        AgentEvent::Finished { worker: 0 },
    ] {
        assert_eq!(closes(&e), Some(Closed::Over), "{e:?}");
    }
}

#[test]
fn looking_and_other_assistants_leave_it_open() {
    for e in [
        planned(0, ActionKind::Look),
        AgentEvent::Status {
            worker: 0,
            text: "Thinking…".into(),
        },
        AgentEvent::Started {
            worker: 0,
            prompt: "open my email".into(),
        },
        AgentEvent::ReplyAbandoned { worker: 0 },
        planned(cc_core::workers::BACKGROUND_BASE, ActionKind::Click),
        AgentEvent::Reply {
            worker: 1,
            text: "Done in the background.".into(),
        },
        AgentEvent::Finished {
            worker: cc_core::workers::BACKGROUND_BASE,
        },
    ] {
        assert_eq!(closes(&e), None, "{e:?}");
    }
}

#[test]
fn the_words_are_joined_as_one_request() {
    assert_eq!(join("open my email", "from Bob"), "open my email from Bob");
    assert_eq!(
        join("Open my email.", "From Bob."),
        "Open my email From Bob."
    );
    assert_eq!(
        join("  open my email ", " from Bob "),
        "open my email from Bob"
    );
    assert_eq!(
        join("search for flights,", "to Denver"),
        "search for flights, to Denver"
    );
    assert_eq!(
        join("Is it raining?", "In Boston?"),
        "Is it raining? In Boston?"
    );
    assert_eq!(join("open my email", ""), "open my email");
}

#[test]
fn our_lines_wait_for_him_while_he_goes_on_but_not_for_ever() {
    assert!(holds(true, Duration::ZERO));
    assert!(holds(true, HOLD - Duration::from_millis(1)));
    assert!(!holds(true, HOLD), "then as before: the line plays");
    assert!(!holds(false, Duration::ZERO), "nothing to wait for");
    assert!(HOLD <= Duration::from_secs(3), "a few words, not a speech");
}

#[test]
fn hearing_him_outlasts_the_window_closing() {
    let t = Instant::now();
    let mut c = CarryOn::new(Duration::from_secs(5));
    c.sent("open my email", t);
    assert!(!c.is_hearing());
    c.hearing(true);
    // The turn acted while he talked: his words become a note, still his.
    c.close(Closed::Acted);
    assert!(c.is_hearing());
    c.hearing(false);
    assert!(!c.is_hearing());
}
