//! What a request orders done, each from its verb on. Only the beginning is
//! sure to be an order: "find a hotel that is cheap and close to the airport"
//! closes nothing.

use super::whereabouts::{FETCHES, LOOKS, tasks};
use super::{pointing::TIMES, sentences};

/// "Shops that are cheap and open late", wherever it stands.
const OPEN_FOR_BUSINESS: [&str; 7] = ["late", "now", "until", "till", "today", "at", "on"];
/// The same, after the beginning of the request.
const OPEN_LATER: [&str; 13] = [
    "all", "past", "early", "every", "daily", "during", "after", "before", "from", "right",
    "source", "between", "around",
];
/// "Close to the airport", "close enough".
const NEARBY: [&str; 4] = ["to", "by", "enough", "together"];
/// Verbs that are other words too.
const AMBIGUOUS: [&str; 7] = ["open", "close", "display", "launch", "press", "type", "tap"];
/// What an order names after such a verb.
const OBJECTS: [&str; 14] = [
    "it", "them", "the", "that", "this", "these", "those", "my", "a", "an", "its", "their", "one",
    "both",
];

fn is(word: Option<&String>, of: &[&str]) -> bool {
    word.is_some_and(|w| of.contains(&w.as_str()))
}

/// Whether `t`, which comes after the beginning of a sentence, may be an
/// order. `seeks`: the sentence looks something up or fetches it, so what
/// follows most likely describes that.
fn later_order(t: &[String], seeks: bool) -> bool {
    let (verb, next) = (t.first(), t.get(1));
    let counted = next.is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit()));
    let business = is(verb, &["open"]) && (counted || is(next, &OPEN_LATER));
    if business {
        return false;
    }
    let dated = is(next, &["this", "these"]) && is(t.get(2), &TIMES);
    !(seeks && is(verb, &AMBIGUOUS)) || is(next, &OBJECTS) && !dated
}

/// Whether `text` begins with looking something up or fetching it.
pub(super) fn seeks(text: &str) -> bool {
    let first = sentences(text).into_iter().flatten().next();
    first.is_some_and(|c| {
        let t = tasks(&c)[0];
        is(t.first(), &LOOKS) || is(t.first(), &FETCHES)
    })
}

/// The orders in `text`, in words.
pub(super) fn orders(text: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for sentence in sentences(text) {
        let (mut begins, mut seeks) = (true, false);
        for clause in &sentence {
            for t in tasks(clause) {
                let idiom = is(t.first(), &["close"]) && is(t.get(1), &NEARBY)
                    || is(t.first(), &["open"]) && is(t.get(1), &OPEN_FOR_BUSINESS);
                if !idiom && (begins || later_order(t, seeks)) {
                    out.push(t.to_vec());
                }
                begins = false;
                seeks |= is(t.first(), &LOOKS) || is(t.first(), &FETCHES);
            }
        }
    }
    out
}
