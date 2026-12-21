//! Complaints in the user's own words ("that didn't work", "it's stuck"),
//! matched locally: some anywhere in a sentence, some only when they are all
//! that was said, and a bare word ("Frozen.", "stuck") only with what it is
//! about. When unsure, it is no complaint.

use super::phrases::normalize;
use std::collections::HashSet;

/// Complaints, as whole words anywhere in what was said: these are about
/// what the assistant did even inside a longer sentence.
const COMPLAINTS: &[&str] = &[
    "didn't work",
    "did not work",
    "doesn't work",
    "does not work",
    "hasn't worked",
    "has not worked",
    "won't work",
    "will not work",
    "not right",
    "that's wrong",
    "that is wrong",
    "it's wrong",
    "that's not it",
    "that's not correct",
    "that is not correct",
    "that's incorrect",
    "it's broken",
    "it is broken",
    "that's broken",
    "this is broken",
    "keep getting it wrong",
    "keeps getting it wrong",
    "got it wrong",
    "did it wrong",
    "doing it wrong",
    "not what i asked for",
    "not what i asked",
    "not what i wanted",
    "isn't working",
    "is not working",
    "not working",
    "stopped working",
    "wrong again",
    "didn't do what i asked",
    "did not do what i asked",
];

/// Complaints only when they are all that was said: elsewhere they are about
/// something else ("nothing happened in the news today", "is something wrong
/// with my email", "the upload failed").
const WHOLE_ONLY: &[&str] = &[
    "nothing happened",
    "nothing's happening",
    "nothing is happening",
    "nothing happens",
    "gone wrong",
    "went wrong",
    "going wrong",
    "nothing came up",
    "nothing comes up",
    "nothing's coming up",
    "nothing is coming up",
    "still nothing",
    "failed",
    "stuck",
    "frozen",
    "froze",
    "crashed",
    "not responding",
    "won't open",
    "will not open",
    "not doing anything",
    "doesn't do anything",
    "does not do anything",
    "didn't do anything",
    "won't do anything",
    "not correct",
    "incorrect",
    "something's wrong",
    "something is wrong",
    "there's something wrong",
    "there is something wrong",
    "something's broken",
    "something is broken",
    "there's a problem",
    "there is a problem",
];

/// Complaints that are one of the assistant's own answers when said bare
/// ("Frozen." is a film, "stuck" a word): they count only with a
/// [`SUBJECTS`] word ("it's stuck", "the computer froze").
const NEEDS_SUBJECT: &[&str] = &[
    "failed",
    "stuck",
    "frozen",
    "froze",
    "crashed",
    "not responding",
    "won't open",
    "will not open",
    "not doing anything",
    "doesn't do anything",
    "does not do anything",
    "didn't do anything",
    "won't do anything",
];

/// What a complaint can be about.
const SUBJECTS: &[&str] = &[
    "it",
    "it's",
    "that",
    "that's",
    "this",
    "you",
    "everything",
    "something",
    "something's",
    "computer",
    "computer's",
    "screen",
    "screen's",
];

/// Whether `text` says something went wrong ("that didn't work", "it's
/// broken"; "it's stuck" only on its own).
pub fn is_complaint(text: &str) -> bool {
    contains_any(text, COMPLAINTS) || is_whole_complaint(text)
}

/// Whether `text` holds one of `phrases` as whole words.
fn contains_any(text: &str, phrases: &[&str]) -> bool {
    let said = complaint_words(text);
    phrases.iter().any(|c| said.contains(&format!(" {c} ")))
}

/// `text` normalized for complaints, between spaces: "right now" and
/// "right away" are only "now" ("no, not right now" is no complaint).
fn complaint_words(text: &str) -> String {
    format!(" {} ", normalize(text))
        .replace(" right now ", " now ")
        .replace(" right away ", " now ")
}

/// The most words a complaint said on its own has.
const MAX_COMPLAINT_WORDS: usize = 12;

/// Words that may go with a complaint without making it a request.
const COMPLAINT_FILLERS: &[&str] = &[
    "that",
    "this",
    "it",
    "it's",
    "that's",
    "oh",
    "no",
    "nope",
    "sorry",
    "still",
    "again",
    "just",
    "you",
    "i",
    "think",
    "really",
    "at",
    "all",
    "well",
    "hmm",
    "um",
    "uh",
    "dear",
    "hey",
    "ok",
    "okay",
    "is",
    "was",
    "please",
    "properly",
    "anymore",
    "now",
    "seems",
    "to",
    "be",
    "has",
    "totally",
    "completely",
    "always",
    "keeps",
    "here",
    "then",
    "everything",
    "something",
    "something's",
    "the",
    "my",
    "computer",
    "computer's",
    "screen",
    "screen's",
];

/// Whether `text` is nothing but a complaint ("that didn't work", "no, that's
/// wrong", "it's stuck"): a complaint with other words ("my printer isn't
/// working, can you help", "it didn't work, try again") is an ordinary request.
pub fn is_whole_complaint(text: &str) -> bool {
    let said = complaint_words(text);
    // A complaint on its own is short.
    if said.split_whitespace().count() > MAX_COMPLAINT_WORDS {
        return false;
    }
    let found = |said: &str| -> Vec<&'static str> {
        COMPLAINTS
            .iter()
            .chain(WHOLE_ONLY)
            .filter(|c| said.contains(&format!(" {c} ")))
            .copied()
            .collect()
    };
    // Complaints may overlap ("gone wrong" and "wrong again"): some way of
    // taking them out must leave only fillers.
    fn covered(
        said: &str,
        found: &dyn Fn(&str) -> Vec<&'static str>,
        tried: &mut HashSet<String>,
    ) -> bool {
        if said
            .split_whitespace()
            .all(|w| COMPLAINT_FILLERS.contains(&w))
        {
            return true;
        }
        if !tried.insert(said.to_string()) {
            return false;
        }
        found(said).iter().any(|c| {
            let rest = said.replacen(&format!(" {c} "), " ", 1);
            covered(&rest, found, tried)
        })
    }
    let all = found(&said);
    // "Frozen." alone is a film: a bare word needs what it is about.
    let about = all.iter().any(|c| !NEEDS_SUBJECT.contains(c))
        || said.split_whitespace().any(|w| SUBJECTS.contains(&w));
    !all.is_empty() && about && covered(&said, &found, &mut HashSet::new())
}
