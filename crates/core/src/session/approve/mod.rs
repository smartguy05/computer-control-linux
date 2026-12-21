//! Turning a spoken answer to "Should I …?" into a decision (SPEC §4.2).
//!
//! Fail safe: when in doubt the answer is not [`Answer::Run`]. The user may be
//! nearly blind; a wrong yes can send money or mail he cannot see, while a wrong
//! no only costs him asking again.
//!
//! The rule, in order (word lists in `words.rs`, normalising in `normal.rs`):
//! 1. Normalise: split into words (letters, digits, apostrophes), lowercase, make
//!    curly apostrophes straight, fold spellings ("dont", "ok", "alright",
//!    "nevermind"), join sounds said as two words ("uh huh", "mm hmm") only
//!    when one space or hyphen is between them ("Uh... huh" and "Hm, hmm." are
//!    pondering, not a yes), and drop filler ("um", "uh", "er", "erm", "ah",
//!    "oh", "well"). "okay" is an answer, never filler; "please" is not filler
//!    either (alone it is not an answer, but it may go with one). The wake word
//!    is removed by the caller with [`without_wake`].
//! 2. Any stop phrase anywhere ("stop", "cancel", "never mind", "forget it",
//!    "quit", "abort", "halt", "that's enough"), or "enough" as the whole
//!    answer, gives [`Answer::Stop`], whatever else was said.
//! 3. A request to hear the question again, as the whole answer, gives
//!    [`Answer::Repeat`], perhaps after "sorry", "can you" or "please". This is
//!    checked before the no-words, so "I didn't catch that" asks again instead
//!    of skipping the step; Repeat is never Run, so this is safe.
//! 4. Any negation, hesitation, correction or putting-off word anywhere ("no",
//!    "not", "don't", "never", "wait", "hold on", "maybe", "I guess", "I think
//!    so", "hm", "hmm", "but", "later", "one moment", "just a second", …) gives
//!    [`Answer::Skip`]. "No problem", "no worries" and "why not" are Skip too: a
//!    no-word always wins.
//! 5. Explain phrases count only when they are the whole answer.
//! 6. [`Answer::Run`] only when the **whole** utterance is made of affirmative
//!    phrases (yes-words, "go ahead", "do it", "that's fine", "you bet", an
//!    action word with a short object such as "send it" or "send the email")
//!    and a few glue words ("and", "please", "now", "thanks", "sir", "ma'am").
//!    One unknown word ("hey", a misheard wake word, a TV sentence, "the
//!    cheaper one") and it is not Run. This is a grammar, not a substring
//!    search, so a yes buried in other speech never counts. It is never Run
//!    when the transcript holds anything but words and ordinary sentence
//!    punctuation (any question mark, "yes?", "؟", an emoji such as "👎", a
//!    symbol), when it is longer than [`MAX_WORDS`] words, or when it ends on
//!    a joining word ("yes and…", "okay then") or a filler sound ("yes, um…",
//!    "okay, well"): it was cut off, and the rest may have been "no, wait".
//!    Left out on purpose: a bare "right" ("yeah, right" is a no) and a bare
//!    "go" (often a misheard "no"); "go" counts only after a yes-word.
//! 7. An action word counts only when it is the step's own ([`step_verbs`],
//!    passed to [`interpret_for`]) or names no other action ("continue",
//!    "confirm", "approve"). "Yes, delete it" or "show it" for a purchase is
//!    not a yes. [`interpret`] does not know the step, so only those neutral
//!    words count there. After the verb comes "it", "them" or "that" ("them
//!    all", "pay for it"); at Normal risk also a determiner and one known noun
//!    the step itself names ("send the email" for an email, never "send the
//!    photos" or "send the money" for it), never an adjective or other noun.
//! 8. At [`Risk::High`], Run also needs an explicit yes-word **and** the step's
//!    own action word ("yes, buy it", "okay, send it", "yes go ahead and pay").
//!    A neutral word ("yes, continue", "yes, confirm") or a go-ahead ("yes, do
//!    it") is not enough: only the step's verb shows the user heard what the
//!    step does. A clear yes without both is Unclear, and
//!    [`needs_explicit_yes_for`] tells the caller to ask once more. The generic
//!    [`interpret`] knows no step verb, so at High it never returns Run.
//! 9. Anything else is [`Answer::Unclear`].
//!
//! What the caller must do first: `interpret` cannot tell a real "Okay." from
//! one Whisper invented on a quiet room. Only pass transcripts of audio in which
//! voice activity was detected after the question finished, and treat
//! [`is_silence_artefact`] transcripts ("[BLANK_AUDIO]", "(music)", "Thank
//! you.", "Thanks for watching!", "you") as no answer.
//!
//! Hook for later: a model check (`traits::Judge`, like the follow-up intent
//! check) may look at Unclear answers, but it must fail closed: a timeout, an
//! error or an unsure reply stays Unclear, never Run. It must never see an
//! answer this function already called Stop or Skip.

use crate::action::risk::Risk;

#[cfg(test)]
mod answer_tests;
#[cfg(test)]
mod fuzz_tests;
mod heard;
mod normal;
mod step;
#[cfg(test)]
mod step_tests;
#[cfg(test)]
mod tests;
mod words;

pub use heard::is_silence_artefact;
pub use step::step_verbs;
use words::{
    AGREE, ASKING, DETERMINERS, EXPLAIN, GLUE, HIGH_OBJECTS, JOIN, NEUTRAL, NO, NOUNS, OBJECTS,
    REPEAT, STOP, STOP_ALONE, VERBS, WAIT, YES,
};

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

/// What `transcript` means as an answer to a step of risk `level` whose action
/// words are not known: only "continue", "confirm" and "approve" count as one.
/// Total and panic-free on any text. Prefer [`interpret_for`] with the step's
/// [`step_verbs`].
pub fn interpret(transcript: &str, level: Risk) -> Answer {
    interpret_for(transcript, level, &[])
}

/// What `transcript` means as an answer to a step of risk `level` whose own
/// words are `verbs` (from [`step_verbs`]: its action words, "show" for showing
/// a hidden app, and the nouns it names, such as "email"). Total and
/// panic-free on any text.
pub fn interpret_for(transcript: &str, level: Risk, verbs: &[&str]) -> Answer {
    let w = normal::words(transcript);
    if w.is_empty() {
        return Answer::Unclear;
    }
    if STOP.iter().any(|p| contains(&w, p)) || whole(&w, STOP_ALONE) {
        return Answer::Stop;
    }
    // Before the no-words: "I didn't catch that" asks again, it is not a no.
    if whole(&w, REPEAT) {
        return Answer::Repeat;
    }
    if w.iter().any(|t| NO.contains(&t.as_str())) || WAIT.iter().any(|p| contains(&w, p)) {
        return Answer::Skip;
    }
    if whole(&w, EXPLAIN) {
        return Answer::Explain;
    }
    let settled = is_plain(transcript) && !normal::trails_off(transcript);
    match affirmative(&w, level, verbs) {
        Some(yes) if settled && w.len() <= MAX_WORDS => {
            if level == Risk::High && !(yes.yes_word && yes.own_action) {
                Answer::Unclear
            } else {
                Answer::Run
            }
        }
        _ => Answer::Unclear,
    }
}

/// [`needs_explicit_yes_for`] for a step whose action words are not known.
pub fn needs_explicit_yes(transcript: &str, level: Risk) -> bool {
    needs_explicit_yes_for(transcript, level, &[])
}

/// The answer was a clear yes, but `level` is High and it lacked the step's
/// action word ("yeah", "go ahead", "buy it"): the caller asks once more, "To be
/// sure: should I buy it? Say 'yes, buy it'." Always false at Normal risk, and
/// false for anything that is not a clear yes for this step.
pub fn needs_explicit_yes_for(transcript: &str, level: Risk, verbs: &[&str]) -> bool {
    level == Risk::High
        && interpret_for(transcript, Risk::Normal, verbs) == Answer::Run
        && interpret_for(transcript, Risk::High, verbs) != Answer::Run
}

/// `transcript` without the wake phrase's words, wherever they appear as a whole
/// sequence ("Juniper, yes" → "yes"), ignoring case and punctuation. An empty
/// phrase leaves the transcript as it is. Exact words only: a misheard wake word
/// stays, and the answer is then Unclear and asked again. Everything else,
/// punctuation included, is kept, so "Juniper, yes?" is still a question.
pub fn without_wake(transcript: &str, phrase: &str) -> String {
    let wake: Vec<String> = normal::word_spans(phrase)
        .into_iter()
        .map(|(s, e)| normal::fold(&phrase[s..e]))
        .filter(|w| !w.is_empty())
        .collect();
    if wake.is_empty() {
        return transcript.to_string();
    }
    let spans = normal::word_spans(transcript);
    let folded: Vec<String> = spans
        .iter()
        .map(|&(s, e)| normal::fold(&transcript[s..e]))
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

/// Whether `transcript` holds only words, spaces and ordinary sentence
/// punctuation. Any question mark ("?", "؟", "⸮", the Greek ";"), emoji or
/// other symbol ("❌", "👎", "&") means it is not a plain yes.
fn is_plain(transcript: &str) -> bool {
    transcript.chars().all(|c| {
        normal::is_word_char(c)
            || c.is_whitespace()
            || matches!(
                c,
                '.' | ',' | '!' | ';' | ':' | '-' | '\u{2010}'
                    ..='\u{2014}' | '\u{2026}' | '"' | '\u{201C}' | '\u{201D}'
            )
    })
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
    /// The step's own action word ("buy" for a purchase), not a neutral one.
    own_action: bool,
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
/// least one phrase and not ending on a joining word; `None` otherwise. An
/// action word must be one of `verbs` or [`NEUTRAL`].
fn affirmative(words: &[String], level: Risk, verbs: &[&str]) -> Option<Yes> {
    let mut found = Yes::default();
    let mut agreed = false;
    // A joining word ("and", "then") waits for more of the answer.
    let mut waiting = false;
    let mut i = 0;
    while i < words.len() {
        let rest = &words[i..];
        if let Some(n) = phrase_at(rest, YES) {
            found.yes_word = true;
            i += n;
        } else if let Some(n) = phrase_at(rest, AGREE) {
            agreed = true;
            i += n;
        } else if rest[0] == "go" && found.yes_word {
            // "yes, go": only after a yes-word, as alone it may be a misheard "no".
            agreed = true;
            i += 1;
        } else if VERBS.contains(&rest[0].as_str()) {
            let verb = rest[0].as_str();
            if !verbs.contains(&verb) && !NEUTRAL.contains(&verb) {
                // An action word for some other action: not a yes for this step.
                return None;
            }
            found.own_action |= !NEUTRAL.contains(&verb);
            agreed = true;
            i += 1 + object_len(verb, &words[i + 1..], level, verbs);
        } else if let Some(n) = phrase_at(rest, JOIN) {
            waiting = true;
            i += n;
            continue;
        } else {
            // Anything that is not a known phrase or glue: not a yes.
            i += phrase_at(rest, GLUE)?;
            continue;
        }
        waiting = false;
    }
    (!waiting && (found.yes_word || agreed)).then_some(found)
}

/// How many words after the action word `verb` are its object: "it", "them" or
/// "that", perhaps with "all" ("them all") or, after "pay", "for" ("pay for
/// it"). At Normal risk also a determiner and one of [`NOUNS`] that the step
/// itself names (in `own`, from [`step_verbs`]): "send the email" for "Send the
/// email to Bob", but not "send the photos" or "send the money" for it.
/// Anything else is not part of the object, and so ends the yes.
fn object_len(verb: &str, words: &[String], level: Risk, own: &[&str]) -> usize {
    let lead = usize::from(verb == "pay" && words.first().is_some_and(|w| w == "for"));
    let Some(first) = words.get(lead).map(String::as_str) else {
        return 0;
    };
    let pronouns = if level == Risk::High {
        HIGH_OBJECTS
    } else {
        OBJECTS
    };
    let len = if level == Risk::Normal
        && DETERMINERS.contains(&first)
        && words
            .get(lead + 1)
            .is_some_and(|n| NOUNS.contains(&n.as_str()) && own.contains(&n.as_str()))
    {
        2
    } else if pronouns.contains(&first) {
        1 + usize::from(words.get(lead + 1).is_some_and(|w| w == "all"))
    } else {
        // "pay for" with nothing after it is not an object.
        return 0;
    };
    lead + len
}
