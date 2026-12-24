//! His words about a task we just took to the background by ourselves: "no, do
//! it here", "never mind". Each must be all he says, so a sentence that only
//! holds such words is a request like any other.

use super::{find, words};

/// Verbs such a task may begin with, for "no, download it here".
const VERBS: [&str; 12] = [
    "download", "find", "look", "up", "search", "get", "fetch", "check", "compare", "research",
    "save", "browse",
];

/// Whether `text` is made of `phrases` and the words `around` accepts, with at
/// least one phrase.
fn made_of(text: &str, phrases: &[&str], around: impl Fn(&str) -> bool) -> bool {
    let w = words(text);
    let (mut i, mut said) = (0, false);
    while i < w.len() {
        let longest = phrases
            .iter()
            .filter(|p| find(&w[i..], p) == Some(0))
            .map(|p| p.split(' ').count())
            .max();
        match longest {
            Some(n) => {
                said = true;
                i += n;
            }
            None if around(&w[i]) => i += 1,
            None => return false,
        }
    }
    said
}

/// `word` is a verb of `task`'s own.
fn of_task(word: &str, task: &str) -> bool {
    VERBS.contains(&word) && words(task).iter().any(|w| w == word)
}

/// Whether `text` says, and says only, to do `task` on his screen ("no, do it
/// here", "no, download it here so I can see it").
pub(in crate::workers) fn brings_here(text: &str, task: &str) -> bool {
    const PLACES: [&str; 11] = [
        "here",
        "over here",
        "on my screen",
        "on the screen",
        "in the foreground",
        "in front of me",
        "where i can see",
        "let me watch",
        "i want to watch",
        "not in the background",
        "don't do it in the background",
    ];
    const WHY: [&str; 4] = [
        "so i can see",
        "so i can watch",
        "so that i can see",
        "so that i can watch",
    ];
    const AROUND: [&str; 26] = [
        "do", "run", "bring", "move", "it", "that", "this", "no", "nope", "please", "okay", "ok",
        "actually", "wait", "instead", "just", "sorry", "thanks", "can", "could", "you", "i",
        "want", "rather", "now", "right",
    ];
    // The reason goes with a place, and is none by itself.
    let mut said = words(text).join(" ");
    for why in WHY {
        said = said.replace(why, " ");
    }
    made_of(&said, &PLACES, |w| AROUND.contains(&w) || of_task(w, task))
}

/// Whether `text` says, and says only, not to do `task` at all ("no", "stop",
/// "never mind", "no, cancel that").
pub(in crate::workers) fn calls_off(text: &str, task: &str) -> bool {
    const REFUSALS: [&str; 12] = [
        "no",
        "nope",
        "nah",
        "stop",
        "cancel",
        "never mind",
        "nevermind",
        "forget it",
        "forget that",
        "forget about it",
        "don't",
        "dont",
    ];
    const AROUND: [&str; 19] = [
        "do", "it", "that", "this", "please", "okay", "ok", "actually", "wait", "sorry", "thanks",
        "thank", "you", "just", "the", "not", "now", "task", "all",
    ];
    made_of(text, &REFUSALS, |w| AROUND.contains(&w) || of_task(w, task))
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
