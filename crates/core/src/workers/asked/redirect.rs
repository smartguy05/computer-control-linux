//! His words about a task we just took to the background by ourselves: "no, do
//! it here", "never mind". Each must be all he says, so a sentence that only
//! holds such words is a request like any other: it is read as a lead-in
//! ("actually", "can you", "hold on"), what he wants, and perhaps why, and one
//! word that is none of these makes it something else. So a question ("did you
//! stop that?"), somebody else's words ("he said stop") and a no to it ("don't
//! stop") are never taken for it.

mod lists;

use super::{find, words};
pub(super) use lists::STOPS;
use lists::*;

/// `word` is one of `task`'s own ("download", "iso"), also when that has it as
/// two words ("FreeBSD" for "free BSD"), or a form of its verb ("downloading").
pub(super) fn of_task(word: &str, task: &str) -> bool {
    let own = words(task);
    let stem = word.strip_suffix("ing").filter(|s| s.len() > 2);
    let is = |w: &str| w == word || stem.is_some_and(|s| w == s || w.strip_suffix('e') == Some(s));
    if COMMON.contains(&word) {
        return false;
    }
    own.iter().any(|w| is(w)) || own.windows(2).any(|p| format!("{}{}", p[0], p[1]) == word)
}

/// The longest of `phrases` that `w` begins with, in words.
fn begins(w: &[String], phrases: &[&str]) -> Option<usize> {
    let lengths = phrases
        .iter()
        .filter(|p| find(&w[..w.len().min(p.split(' ').count())], p) == Some(0))
        .map(|p| p.split(' ').count());
    lengths.max()
}

/// Whether `w` is made of `core` phrases and what is said `around` them, with
/// at least one of `core`.
pub(super) fn made_of(
    w: &[String],
    core: &[&[&str]],
    around: &[&[&str]],
    also: impl Fn(&str) -> bool,
) -> bool {
    let (mut i, mut said) = (0, false);
    while i < w.len() {
        let longest = |lists: &[&[&str]]| lists.iter().filter_map(|l| begins(&w[i..], l)).max();
        let (meant, other) = (longest(core), longest(around));
        match (meant, other) {
            (Some(n), other) if other.is_none_or(|o| o <= n) => {
                said = true;
                i += n;
            }
            (_, Some(n)) => i += n,
            _ if also(&w[i]) => i += 1,
            _ => return false,
        }
    }
    said
}

/// `w` without the reason it ends with ("…, I changed my mind"), if it says
/// something before one and nothing to do in it.
pub(super) fn without_reason(w: &[String]) -> &[String] {
    let at = (1..w.len()).find(|&i| begins(&w[i..], REASONS).is_some());
    match at {
        Some(at) => {
            let n = begins(&w[at..], REASONS).unwrap_or(0);
            let why = &w[at + n..];
            let plain = why.len() <= MAX_REASON && !why.iter().any(|w| is(w, GOES_ON));
            if plain { &w[..at] } else { w }
        }
        None => w,
    }
}

fn is(word: &str, of: &[&str]) -> bool {
    of.contains(&word)
}

/// Whether some word that ends a task is turned down ("don't stop that").
pub(super) fn keeps_going(w: &[String]) -> bool {
    (0..w.len()).any(|i| {
        let before = w[..i]
            .iter()
            .rev()
            .find(|w| !is(w, &["you", "please", "just", "to", "ever"]));
        is(&w[i], &["stop", "cancel", "abort", "forget"])
            && before.is_some_and(|b| super::place::denies(b) && b != "no")
    })
}

/// Whether `text` says, and says only, to do `task` on his screen ("no, do it
/// here", "Actually do that here instead of the background.").
pub(in crate::workers) fn brings_here(text: &str, task: &str) -> bool {
    let w = words(text);
    let own = |w: &str| of_task(w, task);
    made_of(without_reason(&w), &[PLACES], &[LEAD_INS, TASK, MOVES], own)
}

/// Whether `text` says, and says only, not to do `task` at all ("no", "stop",
/// "never mind", "can you cancel that download please").
pub(in crate::workers) fn calls_off(text: &str, task: &str) -> bool {
    let w = words(text);
    let said = without_reason(&w);
    let around = &[
        LEAD_INS,
        TASK,
        &[
            "download",
            "downloading",
            "all",
            "all of",
            "anymore",
            "any more",
            "job",
        ][..],
    ];
    let own = |w: &str| of_task(w, task);
    if keeps_going(&w) {
        return false;
    }
    // "No, I already have one" may be about which one.
    let whole = said.len() == w.len();
    made_of(said, &[STOPS], around, own) || whole && made_of(said, &[REFUSALS, STOPS], around, own)
}

/// Whether `text` says, and says only, to end what runs in the background,
/// naming it so ("actually, stop the background task").
pub fn stops_the_background(text: &str) -> bool {
    const NAMED: &[&str] = &[
        "background task",
        "background tasks",
        "background job",
        "background jobs",
        "background download",
        "background downloads",
        "background work",
        "in the background",
        "the background",
    ];
    const AROUND: &[&str] = &[
        "my",
        "your",
        "all",
        "all the",
        "any",
        "everything",
        "what you're doing",
        "what you are doing",
        "whatever you're doing",
        "running",
        "working",
        "download",
        "downloading",
    ];
    let w = words(text);
    let said = without_reason(&w);
    let stops = |w: &String| {
        is(
            w,
            &["stop", "cancel", "abort", "forget", "nevermind", "never"],
        )
    };
    said.iter().any(stops)
        && !keeps_going(&w)
        && made_of(said, &[NAMED], &[STOPS, LEAD_INS, TASK, AROUND], |_| false)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIND: &str = "find and download the latest FreeBSD ISO";

    #[test]
    fn only_a_plain_wish_brings_a_task_here() {
        for yes in [
            "here",
            "No, do that here, please.",
            "actually, let me watch",
            "I want to watch",
            "don't do it in the background",
            "can you do it on my screen instead",
            "no, download it here",
            "no, find it on my screen",
            "no, do it here so I can see it",
            "do it here so I can watch",
        ] {
            assert!(brings_here(yes, FIND), "{yes}");
        }
        for no in [
            "",
            "do it",
            "not here",
            "don't do it on my screen",
            "don't download it here",
            "is it here yet",
            "find a hotel near here",
            "here is the address",
            "do it here at seven",
            "so I can see it",
            "download it",
            "download the lease here",
            // Not what the task does.
            "save it here",
            "look here",
        ] {
            assert!(!brings_here(no, FIND), "{no}");
        }
        assert!(brings_here("look it up here", "look up the opening hours"));
    }

    #[test]
    fn only_a_plain_no_calls_a_task_off() {
        for yes in [
            "no",
            "No thanks.",
            "stop",
            "no, cancel that",
            "never mind",
            "nevermind",
            "actually, forget it",
            "cancel the download",
            "no, don't do that",
            "don't download it",
            "not now, stop",
        ] {
            assert!(calls_off(yes, FIND), "{yes}");
        }
        for no in [
            "",
            "yes",
            "thanks",
            "do it",
            "wait",
            "no, I meant NetBSD",
            "no, the 32-bit one",
            "find the bus stop near the library",
            "cancel my subscription",
            "stop the music",
            "don't open it",
            "no, do it here",
        ] {
            assert!(!calls_off(no, FIND), "{no}");
        }
    }
}
