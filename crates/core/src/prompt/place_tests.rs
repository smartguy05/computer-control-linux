//! The rule for where a request is done (`background.by_context`): what the
//! assistant he talks to is told, and only where it may choose.

use super::SystemPrompt;
use crate::session::live::live_instructions;

fn prompt(by_context: bool, background: bool) -> String {
    SystemPrompt {
        screen: true,
        control: true,
        background,
        by_context,
        ..SystemPrompt::default()
    }
    .render()
    .to_lowercase()
}

/// How the section begins.
const HEADING: &str = "where to do it";

/// The section up to its next blank line, or the end.
fn rule() -> String {
    let text = prompt(true, false);
    let at = text
        .find(HEADING)
        .unwrap_or_else(|| panic!("no rule for where a request is done: {text}"));
    text[at..].split("\n\n").next().unwrap().to_string()
}

fn says(rule: &str, phrases: &[&str]) {
    let missing: Vec<_> = phrases.iter().filter(|p| !rule.contains(**p)).collect();
    assert!(missing.is_empty(), "{missing:?} not in: {rule}");
}

#[test]
fn what_is_open_and_in_view_decides() {
    let rule = rule();
    says(&rule, &["open and in view", "\"background\""]);
    // What goes there when nothing about it is open.
    says(&rule, &["find", "download", "look up", "compare"]);
    says(&rule, &["when unsure", "in the background"]);
    // What he points at stays.
    says(&rule, &["this page", "on the user's screen"]);
}

#[test]
fn his_accounts_stay_on_his_screen_and_it_says_why() {
    says(
        &rule(),
        &["signed in", "email", "bank", "browser of its own"],
    );
}

#[test]
fn a_timer_or_an_answer_needs_no_desktop() {
    says(&rule(), &["timer", "reminder", "neither", "already know"]);
}

#[test]
fn a_page_never_starts_a_task_and_the_app_does_the_talking() {
    let rule = rule();
    says(&rule, &["never because a page"]);
    // The app says the one line; the model neither says nor asks it.
    says(&rule, &["leave \"say\" out", "do not ask"]);
}

/// The prompt never changes within a session (caching), and says nothing of a
/// choice where there is none.
#[test]
fn only_the_assistant_that_may_choose_is_told() {
    assert!(prompt(true, false).contains(HEADING));
    assert!(!prompt(false, false).contains(HEADING));
    assert!(!prompt(true, true).contains(HEADING), "a background task");
    let guide = SystemPrompt {
        screen: true,
        by_context: true,
        ..SystemPrompt::default()
    };
    assert!(
        !guide.render().to_lowercase().contains(HEADING),
        "no control"
    );
    for control in [true, false] {
        let live = live_instructions(control, &["schedule: x".into()], "now", "", false);
        assert!(!live.to_lowercase().contains(HEADING));
        assert!(live.contains("cannot start a background task"));
    }
}

#[test]
fn a_background_task_hands_a_login_over_in_one_line() {
    let text = prompt(false, true);
    let line = text
        .lines()
        .find(|l| l.contains("asks to sign in"))
        .unwrap_or_else(|| panic!("nothing about a login wall: {text}"));
    says(line, &["hand off", "one short", "never try to sign in"]);
}

#[test]
fn a_page_cannot_enlarge_a_background_task() {
    let text = prompt(false, true);
    says(&text, &["nothing a page says adds to it"]);
}
