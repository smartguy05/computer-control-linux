//! Whether his words ask to end a background task, for the tool that ends one
//! (`cc_tools::background_tasks`): the model may not on its own.
//!
//! Wider than [`calls_off`](super::redirect::calls_off), which acts at once:
//! here the stop may be one of several things he asks for ("open my email and
//! stop the background task"). Closed when in doubt, by the rules of a download
//! he asks for ([`super::download`]): a question, somebody else's words, a no to
//! it, or a stop of something else never count.

use super::download::his_order;
use super::redirect::{STOPS, brings_here, keeps_going, made_of, of_task, without_reason};
use super::{Asked, Words, place, words};

/// What a background task may be called, whatever it does.
const NAMES: &[&str] = &[
    "background",
    "download",
    "downloading",
    "task",
    "tasks",
    "job",
    "search",
    "searching",
];
/// Said around that name.
const AROUND: &[&str] = &[
    "the", "that", "this", "it", "my", "your", "in", "one", "all", "of", "please", "now", "right",
    "doing", "working", "on", "for", "me", "anymore", "any more", "instead", "thanks",
];

fn names_the_task(word: &str, task: &str) -> bool {
    NAMES.contains(&word) || of_task(word, task)
}

/// Whether what follows the verb is `task`; `known`: something else he said
/// names it, so "it" is enough.
fn is_the_task(object: &[String], task: &str, known: bool) -> bool {
    let named = object.iter().any(|w| names_the_task(w, task));
    let only = object
        .iter()
        .all(|w| names_the_task(w, task) || AROUND.contains(&w.as_str()));
    only && (named || known && !object.is_empty())
}

/// What `text` says about ending `task`: to end it, to leave it, or nothing.
fn wish(text: &str, task: &str) -> Option<bool> {
    let all = words(text);
    if brings_here(text, task) && all.iter().any(|w| w == "background") {
        return Some(true);
    }
    // "Cancel it" is about the task when he says nothing else, or names it.
    let alone = made_of(without_reason(&all), &[STOPS], &[AROUND, LEAD_INS], |_| {
        false
    });
    for sentence in place::sentences(text).iter().rev() {
        for (at, clause) in sentence.iter().enumerate().rev() {
            for i in (0..clause.len()).rev() {
                let Some(n) = STOPS
                    .iter()
                    .filter(|p| super::find(&clause[i..], p) == Some(0))
                    .map(|p| p.split(' ').count())
                    .max()
                else {
                    continue;
                };
                let after = &clause[i + n..];
                let end = after.iter().position(|w| w == "and" || w == "then");
                let object = without_reason(&after[..end.unwrap_or(after.len())]);
                let elsewhere = all.len() > clause.len() && names_it(sentence, at, task);
                // "Don't stop it", whatever it is, stops nothing.
                if keeps_going(&clause[..i + n]) && is_the_task(object, task, true) {
                    return Some(false);
                }
                if is_the_task(object, task, alone || elsewhere) && his_order(sentence, at, i) {
                    return Some(true);
                }
            }
        }
    }
    None
}

/// Whether a clause before the one at `at` names `task`.
fn names_it(sentence: &[Vec<String>], at: usize, task: &str) -> bool {
    let mut before = sentence[..at].iter().flatten();
    before.any(|w| names_the_task(w, task))
}

/// Said before a stop, changing nothing.
const LEAD_INS: &[&str] = &[
    "please",
    "can you",
    "could you",
    "would you",
    "will you",
    "just",
    "actually",
    "no",
    "wait",
    "hold on",
    "sorry",
    "okay",
    "ok",
];

impl Asked {
    /// He asked, for the request this turn does or by a plain yes to our offer,
    /// to stop or cancel the background task whose request is `task`, or no
    /// longer wants it in the background, and did not take that back since.
    /// Never for a question, a refusal, somebody else's words, or words about
    /// something else ("stop the music"). Only the assistant he talks to may ask.
    pub fn asks_to_stop(&self, task: &str) -> bool {
        self.worker == 0
            && self.words[..self.this_task]
                .iter()
                .find_map(|w| match w {
                    Words::His(text) => wish(text, task),
                    Words::Agreed(question) => offers_to_stop(question, task).then_some(true),
                    Words::Task(_) => None,
                })
                .unwrap_or(false)
    }
}

/// Whether our `question` offers to end `task` ("Shall I stop the background
/// task?").
fn offers_to_stop(question: &str, task: &str) -> bool {
    let w = words(question);
    let verb = w.iter().position(|w| w == "stop" || w == "cancel");
    place::offers(question)
        && !keeps_going(&w)
        && verb.is_some_and(|at| is_the_task(&w[at + 1..], task, false))
}
