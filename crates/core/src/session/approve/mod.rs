//! Turning a spoken answer to "Should I …?" into a decision (SPEC §4.2).
//!
//! Fail safe: when in doubt the answer is not [`Answer::Run`]. The user may be
//! nearly blind; a wrong yes can send money or mail he cannot see, while a wrong
//! no only costs him asking again.
//!
//! The rule, in order (word lists in `words.rs`):
//! 1. Normalise: split into words (letters, digits, apostrophes), lowercase, make
//!    curly apostrophes straight, fold spellings ("dont", "ok", "alright",
//!    "nevermind"), and drop filler ("um", "uh", "er", "erm", "ah", "oh",
//!    "well"). "okay" is an answer, never filler; "please" is not filler either
//!    (alone it is not an answer, but it may go with one). The wake word is
//!    removed by the caller with [`without_wake`].
//! 2. Any stop phrase anywhere ("stop", "cancel", "never mind", "forget it",
//!    "quit", "abort") gives [`Answer::Stop`], whatever else was said.
//! 3. Any negation, hesitation, correction or putting-off word anywhere ("no",
//!    "not", "don't", "never", "wait", "hold on", "maybe", "I guess", "I think
//!    so", "hmm", "but", "later", "tomorrow", …) gives [`Answer::Skip`]. "No
//!    problem" and "no worries" are Skip too: a no-word always wins.
//! 4. Explain and Repeat phrases count only when they are the whole answer,
//!    perhaps after "sorry", "can you" or "please".
//! 5. [`Answer::Run`] only when the **whole** utterance is made of affirmative
//!    phrases (yes-words, "go ahead", "do it", "that's right", an action word with
//!    a short object such as "send it" or "send the email") and a few glue words
//!    ("and", "then", "please", "now", "thanks"). One unknown word ("sir", "hey",
//!    a misheard wake word, a TV sentence) and it is not Run. This is a grammar,
//!    not a substring search, so a yes buried in other speech never counts.
//!    A transcript with a question mark ("yes?", "send it?") is never Run, and
//!    neither is one longer than [`MAX_WORDS`] words.
//! 6. At [`Risk::High`], Run also needs an explicit yes-word **and** an action
//!    word ("yes, buy it", "okay, send it", "yes go ahead and pay"). A clear yes
//!    without both is Unclear, and [`needs_explicit_yes`] tells the caller to ask
//!    once more. The action word is not matched to the step: `interpret` only
//!    knows the level, so "yes, send it" also approves a purchase.
//! 7. Anything else is [`Answer::Unclear`].
//!
//! Hook for later: a model check (`traits::Judge`, like the follow-up intent
//! check) may look at Unclear answers, but it must fail closed: a timeout, an
//! error or an unsure reply stays Unclear, never Run. It must never see an
//! answer this function already called Stop or Skip.

use crate::action::risk::Risk;

#[cfg(test)]
mod fuzz_tests;
#[cfg(test)]
mod tests;
mod words;

use words::{AGREE, ASKING, DETERMINERS, EXPLAIN, GLUE, NO, OBJECTS, REPEAT, STOP, VERBS, YES};

/// Longest answer (in words, after filler) that can still be Run.
pub const MAX_WORDS: usize = 12;

/// What the user meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Answer {
    /// Do the step.
    Run,
    /// Don't do this step; the turn goes on.
    Skip,
    /// Stop the whole request.
    Stop,
    /// Ask the question again.
    Repeat,
    /// Explain what the step will do, then ask again.
    Explain,
    /// Not an answer (noise, a TV, a buried yes, or a bare yes at High risk).
    Unclear,
}

/// What `transcript` means as an answer to a step of risk `level`. Total and
/// panic-free on any text.
pub fn interpret(transcript: &str, level: Risk) -> Answer {
    let w = words::words(transcript);
    if w.is_empty() {
        return Answer::Unclear;
    }
    if STOP.iter().any(|p| contains(&w, p)) {
        return Answer::Stop;
    }
    if w.iter().any(|t| NO.contains(&t.as_str())) {
        return Answer::Skip;
    }
    if whole(&w, EXPLAIN) {
        return Answer::Explain;
    }
    if whole(&w, REPEAT) {
        return Answer::Repeat;
    }
    let questioning = transcript.contains(['?', '¿', '？']);
    match affirmative(&w) {
        Some(yes) if !questioning && w.len() <= MAX_WORDS => {
            if level == Risk::High && !(yes.yes_word && yes.action) {
                Answer::Unclear
            } else {
                Answer::Run
            }
        }
        _ => Answer::Unclear,
    }
}

/// The answer was a clear yes, but `level` is High and it lacked the action word
/// ("yeah", "go ahead", "send it"): the caller asks once more, "To be sure: should
/// I buy it? Say 'yes, buy it'." Always false at Normal risk, and false for
/// anything that is not a clear yes.
pub fn needs_explicit_yes(transcript: &str, level: Risk) -> bool {
    level == Risk::High
        && interpret(transcript, Risk::Normal) == Answer::Run
        && interpret(transcript, Risk::High) != Answer::Run
}

/// `transcript` without the wake phrase's words, wherever they appear as a whole
/// sequence ("Juniper, yes" → "yes"), ignoring case and punctuation. An empty
/// phrase leaves the transcript as it is. Exact words only: a misheard wake word
/// stays, and the answer is then Unclear and asked again. Everything else,
/// punctuation included, is kept, so "Juniper, yes?" is still a question.
pub fn without_wake(transcript: &str, phrase: &str) -> String {
    let wake: Vec<String> = words::word_spans(phrase)
        .into_iter()
        .map(|(s, e)| words::fold(&phrase[s..e]))
        .filter(|w| !w.is_empty())
        .collect();
    if wake.is_empty() {
        return transcript.to_string();
    }
    let spans = words::word_spans(transcript);
    let folded: Vec<String> = spans
        .iter()
        .map(|&(s, e)| words::fold(&transcript[s..e]))
        .collect();
    let mut out = String::with_capacity(transcript.len());
    let (mut copied, mut i) = (0, 0);
    while i < spans.len() {
        if folded[i..].starts_with(&wake) {
            let (start, end) = (spans[i].0, spans[i + wake.len() - 1].1);
            out.push_str(&transcript[copied..start]);
            out.push(' ');
            copied = end;
            i += wake.len();
        } else {
            i += 1;
        }
    }
    out.push_str(&transcript[copied..]);
    out
}

/// Whether `words` holds `phrase` as a contiguous run.
fn contains(words: &[String], phrase: &[&str]) -> bool {
    words.windows(phrase.len()).any(|w| starts(w, phrase))
}

fn starts(words: &[String], phrase: &[&str]) -> bool {
    words.len() >= phrase.len() && words.iter().zip(phrase).all(|(a, b)| a == b)
}

/// Whether `words` is exactly one of `phrases`, perhaps after polite words
/// before it ("sorry, what was that") or "please" after it.
fn whole(words: &[String], phrases: &[&[&str]]) -> bool {
    let is = |w: &[String]| phrases.iter().any(|p| w.len() == p.len() && starts(w, p));
    if is(words) {
        return true;
    }
    let lead = words
        .iter()
        .take_while(|w| ASKING.contains(&w.as_str()))
        .count();
    let mut rest = &words[lead..];
    while rest.last().is_some_and(|w| w == "please") {
        rest = &rest[..rest.len() - 1];
    }
    !rest.is_empty() && is(rest)
}

/// What an affirmative answer held.
#[derive(Debug, Default, Clone, Copy)]
struct Yes {
    /// A yes-word ("yes", "okay", "sure").
    yes_word: bool,
    /// An action word ("send", "buy").
    action: bool,
}

/// The longest phrase from `phrases` at the start of `words`, as its length.
fn phrase_at(words: &[String], phrases: &[&[&str]]) -> Option<usize> {
    phrases
        .iter()
        .filter(|p| starts(words, p))
        .map(|p| p.len())
        .max()
}

/// `Some` when the whole of `words` is affirmative phrases and glue, with at
/// least one phrase; `None` otherwise.
fn affirmative(words: &[String]) -> Option<Yes> {
    let mut found = Yes::default();
    let mut agreed = false;
    let mut i = 0;
    while i < words.len() {
        let rest = &words[i..];
        if let Some(n) = phrase_at(rest, YES) {
            found.yes_word = true;
            i += n;
        } else if let Some(n) = phrase_at(rest, AGREE) {
            agreed = true;
            i += n;
        } else if VERBS.contains(&rest[0].as_str()) {
            found.action = true;
            i += 1 + object_len(&words[i + 1..]);
        } else {
            // Anything that is not a known phrase or glue: not a yes.
            i += phrase_at(rest, GLUE)?;
        }
    }
    (found.yes_word || found.action || agreed).then_some(found)
}

/// How many words after an action word are its object: "it", "them", or a
/// determiner and up to two words ("the email", "my tickets"). Glue ends it.
fn object_len(words: &[String]) -> usize {
    let Some(first) = words.first() else {
        return 0;
    };
    if DETERMINERS.contains(&first.as_str()) {
        let tail = words[1..]
            .iter()
            .take(2)
            .take_while(|w| phrase_at(std::slice::from_ref(w), GLUE).is_none())
            .count();
        if tail > 0 {
            return 1 + tail;
        }
    }
    usize::from(OBJECTS.contains(&first.as_str()))
}
