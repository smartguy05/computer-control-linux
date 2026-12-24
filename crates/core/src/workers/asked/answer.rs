//! Whether his next words answer our question, or are something new. In doubt
//! they are something new: then only they count, and at worst he is asked or
//! helped on his own screen.

use super::{QUESTIONS, words};
use crate::action::risk::Risk;
use crate::session::{Answer, interpret};

/// Words that say yes by themselves, whatever follows ("okay" often only
/// opens a new request).
pub(super) const YES: [&str; 9] = [
    "yes",
    "yeah",
    "yep",
    "yup",
    "sure",
    "correct",
    "exactly",
    "absolutely",
    "definitely",
];
const NO: [&str; 4] = ["no", "nope", "nah", "not"];
/// Said around an answer, not in it.
const AROUND: [&str; 12] = [
    "please", "thanks", "thank", "you", "okay", "ok", "alright", "right", "well", "um", "uh", "oh",
];

/// Words that begin a new request. A list cannot be complete, so words are an
/// answer only when they also look like one ([`is_choice`]).
pub(super) const REQUESTS: [&str; 85] = [
    "add",
    "answer",
    "ask",
    "book",
    "bring",
    "build",
    "buy",
    "calculate",
    "call",
    "can",
    "change",
    "check",
    "clean",
    "click",
    "close",
    "compare",
    "convert",
    "copy",
    "could",
    "count",
    "create",
    "cut",
    "delete",
    "describe",
    "did",
    "do",
    "don't",
    "download",
    "draw",
    "drop",
    "edit",
    "email",
    "explain",
    "fill",
    "find",
    "fix",
    "get",
    "give",
    "go",
    "help",
    "hide",
    "install",
    "let",
    "list",
    "load",
    "look",
    "lower",
    "mail",
    "make",
    "maximize",
    "minimize",
    "move",
    "mute",
    "open",
    "paste",
    "pause",
    "play",
    "press",
    "print",
    "put",
    "raise",
    "read",
    "remember",
    "remind",
    "remove",
    "rename",
    "reply",
    "run",
    "save",
    "say",
    "scroll",
    "search",
    "send",
    "set",
    "show",
    "start",
    "summarize",
    "switch",
    "take",
    "tell",
    "translate",
    "turn",
    "type",
    "when",
    "write",
];
/// Short words that end the matter or put it off.
const CLOSING: [&str; 24] = [
    "hello", "hi", "hey", "bye", "goodbye", "nothing", "none", "neither", "never", "now", "later",
    "yet", "way", "problem", "need", "worries", "more", "louder", "quieter", "slower", "faster",
    "enough", "good", "great",
];
/// Words too common to tie an answer to a question.
const COMMON: [&str; 30] = [
    "the", "and", "for", "you", "your", "this", "that", "these", "those", "with", "from", "into",
    "mean", "want", "should", "shall", "would", "like", "which", "what", "one", "ones", "page",
    "file", "here", "there", "have", "will", "are", "did",
];
/// Ways to name one of the things we asked about.
pub(super) const PICKS: [&str; 14] = [
    "one", "ones", "first", "second", "third", "fourth", "last", "latest", "newest", "oldest",
    "other", "former", "latter", "both",
];

fn is_any(word: &str, of: &[&str]) -> bool {
    of.contains(&word)
}

/// A plain yes, and nothing else.
pub(super) fn is_yes(text: &str) -> bool {
    interpret(text, Risk::Normal) == Answer::Run
}

/// Whether our `question` closes a task ("Is there anything else?"): what he
/// says next begins another.
pub(super) fn closes(question: &str) -> bool {
    let w = words(question);
    w.iter().any(|w| w == "else") && !w.iter().any(|w| w == "or")
}

/// Whether his yes is followed by a request of its own ("yes, look up …"; not
/// "yes, and tell me when it's done").
pub(super) fn asks_anew(text: &str) -> bool {
    if is_yes(text) {
        return false;
    }
    let w = words(text);
    let mut rest = w
        .iter()
        .map(String::as_str)
        .skip_while(|w| is_any(w, &YES) || is_any(w, &AROUND) || is_any(w, &["and", "then"]));
    let (first, second) = (rest.next().unwrap_or(""), rest.next().unwrap_or(""));
    let tells_me = is_any(first, &["tell", "let"]) && second == "me";
    !tells_me && (is_any(first, &REQUESTS) || is_any(first, &QUESTIONS))
}

/// A short choice or correction: "the 64-bit one", "NetBSD", "I meant NetBSD".
fn is_choice(w: &[String], question: &[String]) -> bool {
    let meant = |w: &[String]| {
        w.len() > 2 && w[0] == "i" && is_any(&w[1], &["mean", "meant", "said"]) && w.len() <= 10
    };
    if meant(w) {
        return true;
    }
    let mut w = w;
    while let [first, rest @ ..] = w
        && is_any(first, &AROUND)
    {
        w = rest;
    }
    while let [rest @ .., last] = w
        && is_any(last, &AROUND)
    {
        w = rest;
    }
    let Some(first) = w.first() else {
        return false;
    };
    if w.len() > 6
        || is_any(first, &REQUESTS)
        || is_any(first, &QUESTIONS)
        || w.iter()
            .any(|w| is_any(w, &CLOSING) || is_any(w, &YES[..4]))
    {
        return false;
    }
    let picks = w.iter().any(|w| is_any(w, &PICKS));
    let ties = w
        .iter()
        .any(|w| w.chars().count() > 1 && !is_any(w, &COMMON) && question.contains(w));
    // "Which …?" is answered by a name; a yes-or-no question by a shorter one.
    let open = question
        .iter()
        .any(|q| is_any(q, &["which", "what", "where", "who", "when", "how", "or"]));
    picks || ties || w.len() <= if open { 3 } else { 1 }
}

/// Whether `text` answers `question`: a yes, a short choice, a correction
/// ("no, I meant NetBSD"), or asking to hear it again. Not a bare no, a stop,
/// or a new request.
pub(super) fn answers(text: &str, question: &str) -> bool {
    match interpret(text, Risk::Normal) {
        Answer::Stop => return false,
        Answer::Run | Answer::Repeat | Answer::Explain => return true,
        Answer::Skip | Answer::Unclear => {}
    }
    let (w, question) = (words(text), words(question));
    let Some((first, rest)) = w.split_first() else {
        return false;
    };
    if is_any(first, &YES) && !rest.first().is_some_and(|n| is_any(n, &NO)) {
        return true;
    }
    // "FreeBSD, yes": the choice with its yes after it.
    let w = match w.split_last() {
        Some((last, rest)) if is_any(last, &YES) && !rest.is_empty() => rest,
        _ => &w[..],
    };
    let start = w.iter().take_while(|w| is_any(w, &NO)).count();
    is_choice(&w[start..], &question)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_told_from_a_new_request() {
        let which = "Which release do you want, the 32-bit or the 64-bit?";
        for (text, question) in [
            ("yes", "Do you mean FreeBSD?"),
            ("Yes, and put it in Downloads", "Do you mean FreeBSD?"),
            ("sure", "Do you mean FreeBSD?"),
            ("okay", "Do you mean FreeBSD?"),
            ("FreeBSD, yes", "Do you mean FreeBSD?"),
            ("no, I meant NetBSD", "Do you mean FreeBSD?"),
            ("no, NetBSD", "Do you mean FreeBSD?"),
            ("no, the other one", "Do you mean FreeBSD?"),
            ("the second one", "Do you mean FreeBSD?"),
            ("the 64-bit one please", which),
            ("64", which),
            ("pardon?", which),
            ("the newest", which),
            ("Fedora 41", "Which Linux do you want?"),
        ] {
            assert!(answers(text, question), "{text} / {question}");
        }
        for text in [
            "no",
            "no thanks",
            "not now",
            "no, forget it",
            "stop",
            "never mind",
            "no, do it here",
            "summarize this page",
            "okay, summarize this page",
            "what's the weather",
            "what about the page you read",
            "close this",
            "thanks",
            "thank you",
            "maybe later",
            "I have a headache today",
            "the weather in Denver tomorrow",
            "",
        ] {
            for question in ["Do you mean FreeBSD?", "Which page?", which] {
                assert!(!answers(text, question), "{text} / {question}");
            }
        }
    }
}
