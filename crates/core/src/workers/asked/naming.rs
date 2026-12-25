//! Which words name a background task: its own ("the FreeBSD …"), and what it
//! does ("download", "search"). His words and the task's may spell a name as one
//! word or two ("FreeBSD", "free BSD"): speech to text writes one, the model the
//! other.

use super::redirect::COMMON;
use super::{download, words};

/// What any task may be called.
const ANY_TASK: &[&str] = &["task", "tasks", "job", "jobs", "process", "processes"];
const DOWNLOAD: &[&str] = &["download", "downloads", "downloading"];
const SEARCH: &[&str] = &["search", "searches", "searching"];
/// Verbs of a task that looks something up.
const LOOKS: &[&str] = &["find", "look", "search", "compare", "research"];

/// How many words at the start of `w` are one of `task`'s own, in the other
/// spelling too, or a form of its verb ("downloading"); 0 for none.
pub(super) fn own_words(w: &[String], task: &str) -> usize {
    let own = words(task);
    let common = |w: &String| COMMON.contains(&w.as_str());
    let Some(first) = w.first().filter(|w| !common(w)) else {
        return 0;
    };
    let is = |o: &String| o == first || is_form_of(first, o);
    let joined = |p: &[String]| !p.iter().any(common) && p.concat() == *first;
    if own.iter().any(is) || own.windows(2).any(joined) {
        return 1;
    }
    let two = w.get(1).filter(|w| !common(w));
    let two = two.is_some_and(|second| own.contains(&format!("{first}{second}")));
    if two { 2 } else { 0 }
}

/// "Downloading" of "download", "comparing" of "compare".
fn is_form_of(ing: &str, verb: &str) -> bool {
    let stem = ing.strip_suffix("ing").filter(|s| s.len() > 2);
    stem.is_some_and(|s| verb == s || verb.strip_suffix('e') == Some(s))
}

/// `task` downloads something.
pub(super) fn downloads(task: &str) -> bool {
    let named = words(task).iter().any(|w| is(DOWNLOAD, w));
    named
        || matches!(
            download::download(task, &[task]),
            Some(download::Wish::Yes { .. })
        )
}

/// `word` says what `task` does, or is a word for any task: not only a thing
/// it is about ("the music", which may be playing).
pub(super) fn says_what_it_does(word: &str, task: &str) -> bool {
    let own = words(task);
    is(ANY_TASK, word)
        || is(DOWNLOAD, word) && downloads(task)
        || is(SEARCH, word) && own.iter().any(|w| is(LOOKS, w))
        || is(LOOKS, word) && own.iter().any(|w| w == word)
        || own.iter().any(|w| is_form_of(word, w))
}

/// How many words at the start of `w` name `task` either way.
pub(super) fn names_it(w: &[String], task: &str) -> usize {
    match w.first() {
        Some(first) if says_what_it_does(first, task) => 1,
        _ => own_words(w, task),
    }
}

/// `w` names a thing `task` is about and nothing `task` does: perhaps that
/// thing itself is meant ("stop the music").
pub(super) fn names_only_a_thing(w: &[String], task: &str) -> bool {
    let does = w.iter().any(|w| says_what_it_does(w, task));
    let filler = |w: &str| ["one", "thing"].contains(&w);
    !does && (0..w.len()).any(|i| !filler(&w[i]) && own_words(&w[i..], task) > 0)
}

pub(super) fn is_a_download_word(word: &str) -> bool {
    is(DOWNLOAD, word)
}

fn is(of: &[&str], word: &str) -> bool {
    of.contains(&word)
}
