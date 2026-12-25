//! His words about a task we just took to the background by ourselves: "no, do
//! it here", "never mind". Each must be all he says, so a sentence that only
//! holds such words is a request like any other: it is read as a lead-in
//! ("actually", "can you", "hold on"), what he wants, and perhaps why, and one
//! word that is none of these makes it something else. So a question ("did you
//! stop that?"), somebody else's words ("he said stop") and a no to it ("don't
//! stop") are never taken for it.

mod lists;

use super::naming::{downloads, is_a_download_word, names_it, names_only_a_thing, own_words};
use super::{find, words};
use lists::*;
pub(super) use lists::{COMMON, HERE, LEAD_INS, NOT_THERE, STOPS, TASK, YES};

/// The words of `text`, with "the background" as "background": he may drop the
/// article, or speech to text does.
pub(super) fn said_words(text: &str) -> Vec<String> {
    let w = words(text);
    let next_is = |i: usize| w.get(i + 1).is_some_and(|n| n == "background");
    let kept = |i: &usize| !(w[*i] == "the" && next_is(*i));
    (0..w.len()).filter(kept).map(|i| w[i].clone()).collect()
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
/// at least one of `core`. `also`: how many words at the start of the rest are
/// something else that may be there.
pub(super) fn made_of(
    w: &[String],
    core: &[&[&str]],
    around: &[&[&str]],
    also: impl Fn(&[String]) -> usize,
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
            _ => match also(&w[i..]) {
                0 => return false,
                n => i += n,
            },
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
/// here", "Actually do that here instead of the background."), also after a
/// stop ("cancel that and do it here").
pub(in crate::workers) fn brings_here(text: &str, task: &str) -> bool {
    let w = said_words(text);
    let said = without_reason(&w);
    let around = &[LEAD_INS, YES, TASK, MOVES, IN_BROWSER];
    let own = |w: &[String]| own_words(w, task);
    made_of(said, &[HERE, NOT_THERE], around, own) || is_stopped_to_go_on_here(said, task)
}

/// "Stop, do it here", "stop doing that in the background and do it here".
fn is_stopped_to_go_on_here(said: &[String], task: &str) -> bool {
    let own = |w: &[String]| own_words(w, task);
    (1..said.len()).any(|at| {
        let (stop, rest) = said.split_at(at);
        let joined = is(&rest[0], &["and", "then"]);
        let rest = &rest[usize::from(joined)..];
        let goes_on = begins(rest, STARTS).is_some()
            || joined && (begins(rest, MOVES).is_some() || own(rest) > 0);
        goes_on
            && ends_it(stop, task)
            && made_of(
                rest,
                &[HERE],
                &[LEAD_INS, TASK, MOVES, NOT_THERE, IN_BROWSER],
                own,
            )
    })
}

/// Whether `said` is a stop of `task`, and nothing else.
fn ends_it(said: &[String], task: &str) -> bool {
    let around = &[LEAD_INS, TASK, RUNNING, BACKGROUND];
    let named = |w: &[String]| names_it(w, task);
    !names_only_a_thing(said, task) && made_of(said, &[STOPS], around, named)
}

/// Whether `text` says, and says only, not to do `task` at all ("no", "stop",
/// "never mind", "can you cancel that download please"). What the task is about
/// is not the task: "stop the music" may mean what plays.
pub(in crate::workers) fn calls_off(text: &str, task: &str) -> bool {
    let w = said_words(text);
    let said = without_reason(&w);
    if keeps_going(&w) || names_only_a_thing(said, task) || brings_here(text, task) {
        return false;
    }
    // "No, I already have one" may be about which one.
    let whole = said.len() == w.len();
    let around = &[LEAD_INS, TASK, RUNNING];
    let named = |w: &[String]| names_it(w, task);
    ends_it(said, task) || whole && made_of(said, &[REFUSALS, STOPS], around, named)
}

/// Whether `text` says, and says only, to end what runs in the background,
/// naming it so ("actually, stop the background task"), where `tasks` are the
/// requests of all that run or wait there: all of them end. So with several only
/// words for all do ("stop the background tasks"), and "download" only for
/// tasks that download.
pub fn stops_the_background(text: &str, tasks: &[&str]) -> bool {
    const AROUND: &[&str] = &[
        "my",
        "your",
        "all the",
        "any",
        "both",
        "them",
        "everything",
        "what you're doing",
        "what you are doing",
        "whatever you're doing",
        "working",
        "download",
        "downloads",
        "downloading",
    ];
    const ALL: &[&str] = &[
        "all",
        "both",
        "everything",
        "what",
        "whatever",
        "tasks",
        "jobs",
        "processes",
        "downloads",
    ];
    let w = said_words(text);
    let said = without_reason(&w);
    let stops = |w: &String| {
        is(
            w,
            &["stop", "cancel", "abort", "forget", "nevermind", "never"],
        )
    };
    let named = |w: &[String]| match tasks {
        [only] => names_it(w, only),
        _ => 0,
    };
    let fits = match tasks {
        [] => true,
        [only] => !names_only_a_thing(said, only),
        _ => said.iter().any(|w| is(w, ALL)),
    };
    let says_download = said.iter().any(|w| is_a_download_word(w));
    fits && (!says_download || tasks.iter().all(|t| downloads(t)))
        && said.iter().any(stops)
        && !keeps_going(&w)
        && made_of(
            said,
            &[BACKGROUND],
            &[STOPS, LEAD_INS, TASK, RUNNING, AROUND],
            named,
        )
}

/// Whether `text` is a stop that names the background, for one or all of
/// `tasks`: never one of what runs in front of him, nor a new task for there.
pub(in crate::workers) fn names_a_background_stop(text: &str, tasks: &[&str]) -> bool {
    said_words(text).iter().any(|w| w == "background")
        && (stops_the_background(text, &[]) || tasks.iter().any(|t| calls_off(text, t)))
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
