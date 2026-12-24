//! Whether his words ask to end a background task, for the tool that ends one
//! (`cc_tools::background_tasks`): the model may not on its own.
//!
//! Wider than [`calls_off`](super::redirect::calls_off), which acts at once:
//! here the stop may be one of several things he asks for ("open my email and
//! stop the background task"). Closed when in doubt, by the rules of a download
//! he asks for ([`super::download`]): a question, somebody else's words, a no to
//! it, or a stop of something else never count.

use super::download::his_order;
use super::naming::{names_it, own_words, says_what_it_does};
use super::redirect::{STOPS, brings_here, keeps_going, made_of, without_reason};
use super::{Asked, Words, place, words};

/// Said around a task's name.
const AROUND: &[&str] = &[
    "the",
    "that",
    "this",
    "it",
    "my",
    "your",
    "in",
    "one",
    "all",
    "of",
    "please",
    "now",
    "right",
    "doing",
    "working",
    "on",
    "for",
    "me",
    "anymore",
    "any more",
    "instead",
    "thanks",
    "both",
    "them",
    "everything",
    "that's",
    "running",
];
/// Words for every task there is.
const ALL: &[&str] = &[
    "all",
    "both",
    "everything",
    "tasks",
    "jobs",
    "processes",
    "downloads",
];

/// What his words say about ending one task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wish {
    /// Not to.
    Leave,
    /// To end it. `named`: how many of its own words he used; `all`: he means
    /// every such task.
    End { named: usize, all: bool },
}

/// How many words at the start of `w` name `task` or the background.
fn names(w: &[String], task: &str) -> usize {
    match w.first() {
        Some(first) if first == "background" => 1,
        _ => names_it(w, task),
    }
}

/// How many of `w` are only `task`'s own, not a word for any such task.
fn own_count(w: &[String], task: &str) -> usize {
    let own = |i: &usize| !says_what_it_does(&w[*i], task) && own_words(&w[*i..], task) > 0;
    (0..w.len()).filter(own).count()
}

/// Whether what follows the verb is `task`; `known`: something else he said
/// names it, so "it" is enough.
fn is_the_task(object: &[String], task: &str, known: bool) -> bool {
    let (mut i, mut named) = (0, false);
    while i < object.len() {
        match names(&object[i..], task) {
            0 if AROUND.contains(&object[i].as_str()) => i += 1,
            0 => return false,
            n => {
                named = true;
                i += n;
            }
        }
    }
    named || known && !object.is_empty()
}

/// What `text` says about ending `task`; `None`: nothing.
fn wish(text: &str, task: &str) -> Option<Wish> {
    let all = words(text);
    let stops = |w: &String| STOPS.contains(&w.as_str());
    if brings_here(text, task) && all.iter().any(|w| w == "background" || stops(w)) {
        let named = own_count(&all, task);
        return Some(Wish::End { named, all: false });
    }
    // "Cancel it" is about the task when he says nothing else, or names it.
    let alone = made_of(without_reason(&all), &[STOPS], &[AROUND, LEAD_INS], |_| 0);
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
                let elsewhere = all.len() > clause.len() && is_named_in(&sentence[..at], task);
                // "Don't stop it", whatever it is, stops nothing.
                if keeps_going(&clause[..i + n]) && is_the_task(object, task, true) {
                    return Some(Wish::Leave);
                }
                if is_the_task(object, task, alone || elsewhere) && his_order(sentence, at, i) {
                    let before = match elsewhere {
                        true => sentence[..at].iter().map(|c| own_count(c, task)).sum(),
                        false => 0,
                    };
                    return Some(Wish::End {
                        named: before + own_count(object, task),
                        all: object.iter().any(|w| ALL.contains(&w.as_str())),
                    });
                }
            }
        }
    }
    None
}

/// Whether one of `clauses` names `task`.
fn is_named_in(clauses: &[Vec<String>], task: &str) -> bool {
    let names = |c: &Vec<String>| (0..c.len()).any(|i| names(&c[i..], task) > 0);
    clauses.iter().any(names)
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
    /// something else ("stop the music"). `others` are the other tasks there:
    /// when his words fit one of them as well or better, he did not ask for this
    /// one, unless he means all. Only the assistant he talks to may ask.
    pub fn asks_to_stop(&self, task: &str, others: &[&str]) -> bool {
        if self.worker != 0 {
            return false;
        }
        match self.wish_to_stop(task) {
            Some(Wish::End { all: true, .. }) => true,
            Some(Wish::End { named, .. }) => !others.iter().any(|other| {
                matches!(self.wish_to_stop(other), Some(Wish::End { named: n, .. }) if n >= named)
            }),
            _ => false,
        }
    }

    /// What his newest words about ending `task` say. Words after them may tell
    /// which one he means ("stop the background task" / "Which one?" / "the ISO").
    fn wish_to_stop(&self, task: &str) -> Option<Wish> {
        let mut since = 0;
        for said in &self.words[..self.this_task] {
            let wish = match said {
                Words::His(text) => wish(text, task),
                Words::Agreed(question) => offered(question, task),
                Words::Task(_) => None,
            };
            match wish {
                Some(Wish::End { named, all }) => {
                    let named = named + since;
                    return Some(Wish::End { named, all });
                }
                Some(leave) => return Some(leave),
                None => since += own_count(&words(said.text()), task),
            }
        }
        None
    }
}

/// What a yes to our `question` ends, if it offers to end `task` ("Shall I stop
/// the background task?").
fn offered(question: &str, task: &str) -> Option<Wish> {
    let w = words(question);
    let at = w.iter().position(|w| w == "stop" || w == "cancel")?;
    let object = &w[at + 1..];
    let offers = place::offers(question) && !keeps_going(&w) && is_the_task(object, task, false);
    offers.then(|| Wish::End {
        named: own_count(object, task),
        all: object.iter().any(|w| ALL.contains(&w.as_str())),
    })
}
