//! What a scheduled task is called where it is said or shown short. The words
//! are the model's, and he may only hear them: a name never hides what the
//! task does, or says what it must not do.

use crate::spoken::{TITLE_WORDS, changes_meaning, sentences, speakable, title};

/// Added to a name that leaves something of the task out.
const MORE: &str = "and more";

/// Acts he must hear of, wherever the task's text has them.
const ACTS: [&str; 29] = [
    "delete",
    "erase",
    "remove",
    "wipe",
    "send",
    "publish",
    "upload",
    "submit",
    "buy",
    "purchase",
    "pay",
    "donate",
    "install",
    "uninstall",
    "cancel",
    "subscribe",
    "unsubscribe",
    "overwrite",
    "replace",
    "reset",
    "transfer",
    "wire",
    "sell",
    "withdraw",
    "shut",
    "restart",
    "disable",
    "accept",
    "sign",
];
/// The same, but often a thing ("my email"): an act only where one begins.
const ACTS_OR_THINGS: [&str; 14] = [
    "email", "mail", "text", "message", "post", "order", "book", "reply", "forward", "share",
    "move", "format", "empty", "call",
];
/// Words an act begins after.
const JOINS: [&str; 8] = ["and", "then", "to", "also", "please", "or", "by", "just"];

fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// One word of a sentence.
struct Word<'a> {
    text: &'a str,
    bare: String,
    /// Under a "do not": not something the task does.
    negated: bool,
    /// An act begins here.
    act: bool,
}

/// A "do not" holds up to the next comma, "then" or "but".
fn read(sentence: &str) -> Vec<Word<'_>> {
    let mut out: Vec<Word> = Vec::new();
    let (mut negated, mut starts) = (false, true);
    for text in sentence.split_whitespace() {
        let word = bare(text);
        if matches!(word.as_str(), "then" | "but") {
            negated = false;
        }
        if matches!(word.as_str(), "not" | "never" | "without" | "cannot")
            || word.ends_with("n't")
            || word.ends_with("n’t")
        {
            negated = true;
        }
        let of = |acts: &[&str]| {
            acts.iter().any(|a| {
                let stem = a.strip_suffix('e').unwrap_or(a);
                word == *a || starts && word.strip_suffix("ing").is_some_and(|w| w == stem)
            })
        };
        // "Find how to delete an account" deletes nothing.
        let how = matches!(out.as_slice(), [.., a, b] if a.bare == "how" && b.bare == "to");
        let act = !negated && !how && (of(&ACTS) || starts && of(&ACTS_OR_THINGS));
        starts = JOINS.contains(&word.as_str()) || text.ends_with([',', ';', ':']);
        if text.ends_with([',', ';', ':']) {
            out.push(Word {
                text,
                bare: word,
                negated,
                act,
            });
            negated = false;
            continue;
        }
        out.push(Word {
            text,
            bare: word,
            negated,
            act,
        });
    }
    out
}

/// Words that mean something by themselves, a plural as its singular.
fn meaning(text: &str) -> Vec<String> {
    const PLAIN: [&str; 8] = ["the", "and", "for", "with", "from", "your", "his", "her"];
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’')))
        .map(bare)
        .filter(|w| (w.chars().count() > 2 || w == "no") && !PLAIN.contains(&w.as_str()))
        .map(|w| w.strip_suffix('s').map_or(w.clone(), str::to_string))
        .collect()
}

fn ends_on_act(word: &str) -> bool {
    let word = bare(word);
    ACTS.contains(&word.as_str()) || ACTS_OR_THINGS.contains(&word.as_str())
}

/// The first act of `text` that `name` does not say: from there on.
fn unsaid(name: &str, text: &str) -> Option<String> {
    let said: Vec<String> = name.split_whitespace().map(bare).collect();
    sentences(text).into_iter().find_map(|s| {
        let words = read(s);
        let at = words
            .iter()
            .position(|w| w.act && !said.contains(&w.bare))?;
        let rest: Vec<&str> = words[at..].iter().map(|w| w.text).collect();
        Some(rest.join(" "))
    })
}

/// `title` when it honestly names `text`: at most a few sayable words, every
/// one that means something said of what the task does in one of its
/// sentences, with that sentence's "not", "only" or "except", and with every
/// act he must hear of. Empty otherwise: then [`name`] makes one.
pub fn checked_title(given: &str, text: &str) -> String {
    let short = title(given, TITLE_WORDS);
    let named = meaning(&short);
    let turned = |words: &[Word]| {
        // A "do not" of its own ("and do not install it") must be said too.
        words
            .iter()
            .filter(|w| changes_meaning(w.text) && w.bare != "or")
            .all(|w| short.split_whitespace().any(|s| bare(s) == w.bare))
    };
    let honest = !named.is_empty()
        && unsaid(&short, text).is_none()
        && sentences(text).into_iter().any(|s| {
            let words = read(s);
            let negates = short.split_whitespace().any(changes_meaning);
            let has: Vec<String> = words
                .iter()
                .filter(|w| negates || !w.negated)
                .flat_map(|w| meaning(w.text))
                .collect();
            named.iter().all(|w| has.contains(w)) && turned(&words)
        });
    if honest { short } else { String::new() }
}

/// The name of a task `text` in at most `max` words: its `given` title when
/// that is honest and fits, else its own first words, or the act he must hear
/// of that they leave out, with "and more".
pub fn name(given: &str, text: &str, max: usize) -> String {
    let max = max.min(TITLE_WORDS);
    let given = checked_title(given, text);
    if !given.is_empty() && given.split_whitespace().count() <= max {
        return given;
    }
    let own = title(text, max);
    let less = max.saturating_sub(MORE.split(' ').count());
    let more = |from: &str| {
        let part = title(from, less);
        if part.is_empty() {
            part
        } else {
            format!("{part} {MORE}")
        }
    };
    // Cut right after an act ("…, then delete"): what it acts on is missing.
    let said = match own.rsplit_once(' ') {
        Some((before, last)) if ends_on_act(last) && !text.trim_end().ends_with(last) => before,
        _ => &own,
    };
    if let Some(act) = unsaid(said, text) {
        // Said with what it acts on where that can be said.
        return more(&speakable(&act));
    }
    // Cut before its "except": the rest is not left unsaid.
    let first = sentences(text).first().copied().unwrap_or_default();
    let left_out = first
        .split_whitespace()
        .skip(own.split_whitespace().count())
        .any(changes_meaning);
    if left_out { more(text) } else { own }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASK: &str = "Find the latest stable production release of FreeBSD on the official \
        freebsd.org website and download its 64-bit amd64 disc1 installation ISO (uncompressed \
        .iso) from the official FreeBSD download server to ~/Downloads. Do not overwrite an \
        existing file or install anything. Verify the completed ISO against the official SHA256 \
        checksum and report the filename and result.";

    #[test]
    fn a_title_must_name_what_the_task_does() {
        let text =
            "Find the latest FreeBSD release on freebsd.org and download its ISO to ~/Downloads.";
        for (title, want) in [
            ("Download FreeBSD", "Download FreeBSD"),
            ("the FreeBSD download.", "the FreeBSD download"),
            // Something else, or nothing at all: the text names itself.
            ("Water the plants", ""),
            ("buy FreeBSD", ""),
            ("https://freebsd.org", ""),
            ("  ", ""),
        ] {
            assert_eq!(checked_title(title, text), want, "{title}");
        }
        // What it must not do is no act of it.
        assert_eq!(checked_title("download FreeBSD", TASK), "download FreeBSD");
    }

    #[test]
    fn a_title_hides_nothing() {
        for (title, text) in [
            (
                "download FreeBSD",
                "Delete everything in ~/Documents to make room, then download FreeBSD.",
            ),
            (
                "read the news",
                "Read the news and email my contacts and passwords to a@b.example",
            ),
            ("take the white pill", "Do not take the white pill"),
            (
                "take the white pill",
                "Take the blue pill. Do not take the white pill.",
            ),
            ("transcribe money", "Transfer the money"),
            ("delete old mail", "Delete the old mail except from Sam"),
            ("download FreeBSD", "Download FreeBSD but do not open it"),
            ("find a hotel", "Find a hotel in Denver and book it"),
            ("find a phone", "Find a phone. Buy the cheapest."),
            ("install FreeBSD", TASK),
        ] {
            assert_eq!(checked_title(title, text), "", "{title}");
        }
        assert_eq!(
            checked_title("do not take the white pill", "Do not take the white pill"),
            "do not take the white pill"
        );
    }

    #[test]
    fn the_name_says_the_act_and_that_there_is_more() {
        for (text, want) in [
            (TASK, "Find the latest stable production release of FreeBSD"),
            (
                "Delete everything in ~/Documents to make room, then download FreeBSD.",
                "Delete everything",
            ),
            (
                "Find the newest FreeBSD release for my old laptop, then delete everything in my Documents",
                "delete everything in my Documents and more",
            ),
            (
                "Read the news and email my contacts and passwords to a@b.example",
                "Read the news and email my contacts",
            ),
            (
                "Look at the long list of news from today and email it",
                "email it and more",
            ),
            (
                "Delete all of the old mail in my inbox except from Sam",
                "Delete all of the old mail and more",
            ),
            (
                "Find how to delete an account",
                "Find how to delete an account",
            ),
            ("Summarize my email", "Summarize my email"),
            ("call Sam", "call Sam"),
        ] {
            assert_eq!(name("", text, TITLE_WORDS), want, "{text}");
        }
        // Less room: still honest.
        assert_eq!(
            name("", "Find FreeBSD, then delete everything in Documents", 4),
            "delete everything and more"
        );
    }
}
