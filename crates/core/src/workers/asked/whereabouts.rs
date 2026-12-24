//! Where his words put a request: on his screen, in the background, on no
//! desktop at all, or nowhere in particular, which leaves it to the assistant
//! (`background.by_context`). Only his own words count, never a page's or the
//! model's. The rules are fixed by `where_tests.rs`; what he points at is in
//! `pointing.rs`.

use super::pointing::{names_his_screen, speaks_of_what_he_sees};
use super::{Asked, Words, has, opens_with_a_time, place, time, words};

/// Where a request is to be done, as far as his words say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    /// He asked for the background, or agreed to it.
    Background,
    /// On his screen: he said so ("on my screen", "open …", "show me …") or
    /// speaks of what is on it ("this page", "that button", "click …").
    Here,
    /// Not for now or not on a desktop: a named time, a timer, a reminder,
    /// something to remember.
    NoDesktop,
    /// They do not say. The assistant decides from what is in view.
    Open,
}

/// Longest question of ours that goes with a task, in words.
const QUESTION_WORDS: usize = 40;

/// Said before what he asks for.
const FILLERS: [&str; 27] = [
    "please",
    "can you",
    "could you",
    "would you",
    "will you",
    "i want you to",
    "i need you to",
    "i'd like you to",
    "i would like you to",
    "i want to",
    "i'd like to",
    "go ahead and",
    "help me",
    "just",
    "okay",
    "ok",
    "hey",
    "well",
    "so",
    "um",
    "uh",
    "yes",
    "no",
    "now",
    "also",
    "actually",
    "instead",
];
/// Looking something up: a day in the request is what to look up.
const LOOKS: [&str; 7] = [
    "find", "look", "search", "research", "compare", "check", "browse",
];
/// Getting something: a day in the request is when, except after "for".
const FETCHES: [&str; 6] = ["download", "get", "fetch", "grab", "save", "install"];
const TIMERS: [&str; 9] = [
    "timer",
    "timers",
    "alarm",
    "alarms",
    "reminder",
    "reminders",
    "countdown",
    "stopwatch",
    "schedule",
];
const SETS: [&str; 14] = [
    "set", "start", "stop", "cancel", "clear", "delete", "remove", "change", "make", "add",
    "create", "snooze", "pause", "list",
];
const DAYS: [&str; 11] = [
    "today",
    "tomorrow",
    "tonight",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "weekend",
];

fn is(word: Option<&String>, of: &[&str]) -> bool {
    word.is_some_and(|w| of.contains(&w.as_str()))
}

/// `w` without the [`FILLERS`] it begins with.
pub(super) fn bare(mut w: &[String]) -> &[String] {
    while let Some(n) = FILLERS
        .iter()
        .find(|p| w.len() > p.split(' ').count() && super::find(w, p) == Some(0))
        .map(|p| p.split(' ').count())
    {
        w = &w[n..];
    }
    w
}

/// What `clause` tells us to do, each from its verb on: its beginning, and
/// what follows an "and" or a "then" (not in "how to clean and open …").
pub(super) fn tasks(clause: &[String]) -> Vec<&[String]> {
    let mut out = vec![bare(clause)];
    if !has(clause, "how to") && !has(clause, "how do") {
        out.extend(
            (1..clause.len())
                .filter(|&i| matches!(clause[i - 1].as_str(), "and" | "then"))
                .map(|i| bare(&clause[i..])),
        );
    }
    out
}

/// `w` without the days that say what it is about ("flights for Friday").
fn without_subject_days(w: &[String]) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut rest = w;
    while let Some((first, after)) = rest.split_first() {
        let day = usize::from(is(after.first(), &["this", "next", "the"]));
        if first == "for" && is(after.get(day), &DAYS) {
            rest = &after[day + 1..];
            continue;
        }
        out.push(first);
        rest = after;
    }
    out.join(" ")
}

/// Whether `text` is for later, or for a tool that needs no desktop.
fn needs_no_desktop(text: &str) -> bool {
    let clauses = place::clauses(text);
    let tasks: Vec<&[String]> = clauses.iter().flat_map(|c| tasks(c)).collect();
    let begins = |of: &[&str]| tasks.iter().any(|t| is(t.first(), of));
    let sets_a_timer = tasks
        .iter()
        .any(|t| is(t.first(), &SETS) && t.iter().take(5).any(|w| is(Some(w), &TIMERS)));
    if sets_a_timer || begins(&["remember", "remind", "schedule", "forget"]) {
        return true;
    }
    let w = words(text);
    if opens_with_a_time(&bare(&w).join(" ")) {
        return true;
    }
    let (fetches, looks) = (begins(&FETCHES), begins(&LOOKS));
    if looks && !fetches {
        return time::puts_off(text);
    }
    let w: Vec<String> = w
        .into_iter()
        // "Download the bus schedule" sets nothing.
        .filter(|w| !fetches || !TIMERS.contains(&w.as_str()))
        .collect();
    time::names_a_time(&without_subject_days(&w))
}

/// Where `text` puts a request. `begins`: it is the request itself, so what it
/// points at is on his screen, not in a question of ours. `timeless`: he said
/// "now" since.
fn place_of(text: &str, begins: bool, timeless: bool) -> Option<Where> {
    if !timeless && needs_no_desktop(text) {
        return Some(Where::NoDesktop);
    }
    match place::background(text) {
        Some(true) => return Some(Where::Background),
        Some(false) => return Some(Where::Here),
        None => {}
    }
    (names_his_screen(text) || speaks_of_what_he_sees(text, begins)).then_some(Where::Here)
}

impl Asked {
    /// Where his words put this request; the newest that say it win, and in
    /// one breath a named background wins over "open" and "show me".
    pub fn place(&self) -> Where {
        let task = &self.words[..self.this_task];
        let mut now = false;
        for (i, w) in task.iter().enumerate() {
            let said = match w {
                Words::His(text) => {
                    let begins = i + 1 == task.len() && !self.from_background;
                    let said = place_of(text, begins, now);
                    now |= time::says_now(text);
                    said
                }
                Words::Agreed(q) if place::offers_background(q) => Some(Where::Background),
                Words::Agreed(q) if !now && place::offers(q) && time::names_a_time(q) => {
                    Some(Where::NoDesktop)
                }
                Words::Agreed(_) | Words::Task(_) => None,
            };
            if let Some(place) = said {
                return place;
            }
        }
        if self.from_background {
            Where::Background
        } else {
            Where::Open
        }
    }

    /// The request in his own words, for a task the assistant chose the
    /// background for: with our question and his answer when there was one, and
    /// nothing the model or a page added. `None` when his words are not known.
    pub fn task(&self) -> Option<String> {
        // A quotation cannot end early.
        let quoted = |text: &str| text.trim().replace(['"', '“', '”'], "'");
        let mut out = String::new();
        let mut question: Option<String> = None;
        for i in (0..self.this_task).rev() {
            if let Words::His(text) | Words::Task(text) = &self.words[i] {
                match question.take() {
                    _ if out.is_empty() => out.push_str(text),
                    Some(q) => {
                        out.push_str(&format!(" (Asked \"{q}\", they said: {})", quoted(text)));
                    }
                    None => out.push_str(&format!(" (They added: {})", quoted(text))),
                }
            }
            if let Some((_, q)) = self.questions.iter().find(|(after, _)| *after == i) {
                let w: Vec<&str> = q.split_whitespace().collect();
                let cut = &w[w.len().saturating_sub(QUESTION_WORDS)..];
                question = Some(quoted(&cut.join(" ")));
            }
        }
        (!out.is_empty()).then_some(out)
    }
}
