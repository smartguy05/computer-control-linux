//! Whether words ask for a download, or refuse it (the owner's rule,
//! 2026-12-23: only a download he asked for himself runs without a question).
//!
//! Closed when in doubt: a verb counts only where he tells us to do it ("…
//! and download it", "can you get me the ISO", "I want to save this file"),
//! never in a question ("do I need to …", or one about it right after: "should
//! I?"), in somebody else's words ("the website says to download …", also after
//! a comma or in quotes) or as a noun ("the download page"). A verb for more
//! than files ("get", "save", "put") needs a file after it. At worst he is
//! asked.

mod kinds;
mod lists;
mod offer;

use super::place::{denies, sentences, turned_down_by};
use super::{QUESTIONS, find, words};
use kinds::*;
use lists::*;
pub(super) use offer::offers_download;

/// What words say about a download.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wish {
    /// Not, or no longer.
    No,
    /// He asks for one; `program`: for a program's file, or what may be one.
    Yes { program: bool },
}

/// The words at `after` up to the next "and".
fn object(after: &[String]) -> &[String] {
    let end = after.iter().position(|w| w == "and" || w == "then");
    let words = &after[..end.unwrap_or(after.len())];
    match words {
        [me, rest @ ..] if me == "me" || me == "us" => rest,
        _ => words,
    }
}

fn is_it(object: &[String]) -> bool {
    object.first().is_some_and(|w| is(THESE, w)) && object.get(1).is_none_or(|w| is(AFTER_IT, w))
}

fn names_a_file(object: &[String]) -> bool {
    object.iter().any(|w| is(FILES, w) || is(PROGRAMS, w))
}

/// "My work", "the spreadsheet", "changes"; not "my seat".
fn is_his_work(object: &[String]) -> bool {
    match object {
        [only] if only == "changes" => true,
        [d, _, ..] if is(DETERMINERS, d) => !object.iter().any(|w| is(NO_FILE, w)),
        _ => false,
    }
}

/// Whether the verb at `i` of `w` is about a download, whoever is to do it.
fn fetches_at(w: &[String], i: usize) -> bool {
    let rest = object(&w[i + 1..]);
    let next = rest.first().map_or("", String::as_str);
    match w[i].as_str() {
        "download" => !is(NOUN, next) && next != "nothing",
        "downloading" => i > 0 && is(&["start", "begin"], &w[i - 1]),
        "install" => true,
        "save" => rest.is_empty() || is_it(rest) || names_a_file(rest) || is_his_work(rest),
        // Not "get rid of the file", "get to the document".
        "get" | "fetch" | "grab" => {
            !is(
                &["rid", "to", "into", "back", "out", "in", "on", "up"],
                next,
            ) && names_a_file(rest)
        }
        "put" => {
            let downloads = rest.iter().position(|w| w == "downloads").or_else(|| {
                rest.windows(2)
                    .position(|p| p[0] == "download" && p[1] == "folder")
            });
            (is_it(rest) || names_a_file(rest)) && downloads.is_some_and(|at| at > 1)
        }
        _ => false,
    }
}

/// `before` without the words that only begin the download named after them:
/// "start the | download", "go ahead with the | download".
fn before_the_noun(before: &[String]) -> &[String] {
    let n = before.len();
    let ends = |tail: &[&str]| n >= tail.len() && before[n - tail.len()..] == *tail;
    for the in ["the", "that", "this"] {
        if ends(&["go", "ahead", "with", the]) {
            return &before[..n - 4];
        }
        if ends(&["start", the]) || ends(&["begin", the]) {
            return &before[..n - 2];
        }
    }
    before
}

/// Whether the words right before a verb (after the last "and") make it a
/// request of his.
fn is_a_request(own: &[String]) -> bool {
    let mut own: Vec<&str> = own
        .iter()
        .map(String::as_str)
        .filter(|w| !is(FILLERS, w))
        .collect();
    // A time or a place first: "tonight at 7 …", "from freebsd.org …".
    let ends_one =
        |w: &str| is(TIMES, w) || is(SITES, w) || w.chars().all(|c| c.is_ascii_digit() || c == ':');
    if let Some(last) = own.iter().rposition(|w| ends_one(w)) {
        let opens = is(TIMES, own[0])
            || is(PLACE_OPENERS, own[0])
            || is(&["in", "every"], own[0])
            || own[0].starts_with(|c: char| c.is_ascii_digit());
        if opens && !own[..last].iter().any(|w| is(SUBJECTS, w)) {
            own.drain(..=last);
        }
    }
    let mut own = own.join(" ");
    loop {
        if FORMS.contains(&own.as_str()) {
            return true;
        }
        let ends = |tail: &str| own == tail || own.ends_with(&format!(" {tail}"));
        if ASKING_US.iter().any(|a| ends(a)) {
            return true;
        }
        let Some(step) = STEPS_IN.iter().find(|s| ends(s)) else {
            return false;
        };
        own.truncate(own.len() - step.len());
        own.truncate(own.trim_end().len());
    }
}

/// Whether what comes before "and" or "so" (`so`) leaves the rest his request:
/// not a question, nor about somebody or something else.
fn leads_on(lead: &[String], so: bool) -> bool {
    let lead: Vec<&str> = lead
        .iter()
        .map(String::as_str)
        .skip_while(|w| is(FILLERS, w))
        .collect();
    let Some(first) = lead.first() else {
        return true;
    };
    let second = lead.get(1).copied().unwrap_or("");
    let asks = is(&QUESTIONS, first)
        || is(ASKING_OPENERS, first) && second != "you"
        || is(&["do", "have"], first) && is(PRONOUNS, second);
    // "There is no manual here so download it".
    let about_it = is(NOT_HIS_OPENERS, first)
        && !(so && is(DETERMINERS, first) || so && is(&["it", "there"], first));
    !asks && !about_it
}

/// Whether the words before a verb make it a request of his.
fn he_asks(before: &[String]) -> bool {
    let joint = before
        .iter()
        .rposition(|w| is(&["and", "then", "so"], w))
        .filter(|at| *at > 0);
    let (lead, own) = match joint {
        Some(at) => (&before[..at], &before[at + 1..]),
        None => (&before[..0], before),
    };
    let so = joint.is_some_and(|at| before[at] == "so");
    let told = before.iter().enumerate().any(|(i, w)| {
        let me = before.get(i + 1).is_some_and(|n| n == "me");
        is(OTHERS, w) && !(me && is(&["tell", "ask"], w))
    });
    !told && leads_on(lead, so) && is_a_request(own)
}

/// Whether the words before a download refuse it. "There is no manual here so
/// …" says nothing about what follows.
fn refuses(before: &[String]) -> bool {
    let at = before
        .iter()
        .rposition(|w| w == "so")
        .map_or(0, |at| at + 1);
    turned_down_by(&before[at..], denies)
}

/// "Stop the download", "never mind the download", "skip downloading it".
fn ends_one(before: &[String]) -> bool {
    let at = before
        .iter()
        .rposition(|w| is(&["and", "then", "so"], w))
        .map_or(0, |at| at + 1);
    let near = &before[at..];
    let ended = near
        .iter()
        .position(|w| is(ENDING, w))
        .filter(|at| !(*at > 0 && denies(&near[at - 1])))
        .or_else(|| find(near, "never mind"));
    ended.is_some_and(|at| !near[at..].iter().any(|w| w == "to"))
}

/// A clause that ends everything he asked for ("never mind", "no, stop").
fn ends_it(clause: &[String]) -> bool {
    let said: Vec<&str> = clause
        .iter()
        .map(String::as_str)
        .filter(|w| !is(FILLERS, w) && !is(&["no", "wait", "actually"], w))
        .collect();
    ENDS_ALL.contains(&said.join(" ").as_str())
}

/// What a refusal or a request is about, when that can be told from another
/// download ("the 32-bit one": "32"); empty for "it" and "anything".
fn told_apart(object: &[String]) -> Vec<&str> {
    if object.iter().any(|w| is(ANY, w)) {
        return Vec::new();
    }
    let says_nothing =
        |w: &str| is(DETERMINERS, w) || is(FILES, w) || is(PROGRAMS, w) || is(TELLS_NOTHING, w);
    object
        .iter()
        .map(String::as_str)
        .filter(|w| !says_nothing(w))
        .collect()
}

/// "Anything else": all but what he asked for.
fn is_the_rest(object: &[String]) -> bool {
    matches!(object, [any, other, ..] if any.starts_with("any") && other == "else")
}

/// What the verb at `i` says about a download; `around`: all he said.
fn verb(w: &[String], i: usize, around: &[String]) -> Option<Wish> {
    let before = &w[..i];
    let next = w.get(i + 1).map_or("", String::as_str);
    if is(&["install", "installing", "save", "saving"], &w[i])
        && (ends_one(before) || w[i].ends_with("ing") && refuses(before))
    {
        return Some(Wish::No);
    }
    if is(&["download", "downloads", "downloading"], &w[i]) && !is(NOUN, next) {
        let ended = ends_one(before)
            // "Leave it in Downloads" ends nothing.
            && (w[i] != "downloads"
                || before
                    .last()
                    .is_some_and(|l| is(DETERMINERS, l) || is(ENDING, l) || l == "all"));
        if ended || w[i] != "downloads" && refuses(before) {
            return Some(Wish::No);
        }
    }
    if !fetches_at(w, i) {
        return None;
    }
    if refuses(before) {
        return Some(Wish::No);
    }
    let own = match w[i].as_str() {
        "download" => before_the_noun(before),
        _ => before,
    };
    let bare_save = w[i] == "save" && object(&w[i + 1..]).is_empty();
    let asks = he_asks(own)
        && !w[i..].iter().any(|w| is(OTHERS_AFTER, w))
        // "I need to save": money, as likely.
        && !(bare_save && own.iter().any(|w| w == "i"));
    asks.then(|| Wish::Yes {
        program: is_program(w, i, around),
    })
}

/// Without what stands in double quotes: somebody's words, or a label.
fn unquoted(text: &str) -> String {
    text.split(['"', '\u{201c}', '\u{201d}'])
        .step_by(2)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a clause asks about what was said before it ("should I?").
fn doubts(clause: &[String]) -> bool {
    let said: Vec<&str> = clause
        .iter()
        .map(String::as_str)
        .skip_while(|w| is(FILLERS, w))
        .take(2)
        .collect();
    DOUBTS.contains(&said.join(" ").as_str())
}

/// Whether a clause before this one in the sentence gives the words of it
/// ("tell Bob, …"; not "tell me how big it is, then …").
fn dictates(clause: &[String], next: &[String]) -> bool {
    clause.iter().enumerate().any(|(i, w)| {
        let me = clause.get(i + 1).is_some_and(|n| n == "me");
        let written = w == "write" && next.iter().any(|w| w == "save");
        is(DICTATING, w) && !written && !(me && is(&["tell", "ask"], w))
    })
}

/// Whether the verb at `i` of the clause `at` of `sentence` is an order of his,
/// not a question, a refusal, or somebody else's words ("tell Bob to …").
pub(super) fn his_order(sentence: &[Vec<String>], at: usize, i: usize) -> bool {
    const LEAD_INS: &[&str] = &[
        "no", "nope", "wait", "actually", "sorry", "well", "hold", "on",
    ];
    let clause = &sentence[at];
    let own: Vec<String> = clause[..i]
        .iter()
        .filter(|w| !is(LEAD_INS, w))
        .cloned()
        .collect();
    let theirs = sentence.iter().flatten().any(|w| is(REPORTING, w))
        || sentence[..at].iter().any(|c| dictates(c, clause));
    !theirs && !sentence[at..].iter().any(|c| doubts(c)) && he_asks(&own)
}

/// What `text` says about a download, `around` being everything he said for
/// this task. Its last word on it counts, but refusing one file does not take
/// back asking for another.
pub(super) fn download(text: &str, around: &[&str]) -> Option<Wish> {
    let all: Vec<String> = around.iter().flat_map(|t| words(t)).collect();
    let text = unquoted(text);
    let mut in_doubt = false;
    let sentences = sentences(&text);
    let mut refused: Vec<Vec<&str>> = Vec::new();
    // "Don't install anything" is no word about a download he asks for beside
    // it, but takes back one he asked for by "install".
    let mut not_installed = false;
    for sentence in sentences.iter().rev() {
        let reported = sentence.iter().any(|c| c.iter().any(|w| is(REPORTING, w)));
        for (at, clause) in sentence.iter().enumerate().rev() {
            in_doubt |= doubts(clause);
            let theirs = reported || sentence[..at].iter().any(|c| dictates(c, clause));
            if ends_it(clause) {
                return Some(Wish::No);
            }
            for i in (0..clause.len()).rev() {
                let installs = clause[i].starts_with("install");
                let about = || told_apart(object(&clause[i + 1..]));
                match verb(clause, i, &all) {
                    // "Don't download anything else": what he asked for stays.
                    Some(Wish::No) if is_the_rest(object(&clause[i + 1..])) => {}
                    Some(Wish::No) if installs => not_installed = true,
                    Some(Wish::No) if about().is_empty() => return Some(Wish::No),
                    Some(Wish::No) => refused.push(about()),
                    Some(_) if installs && not_installed => return Some(Wish::No),
                    Some(yes) if !theirs && !in_doubt => {
                        let about = about();
                        let another = !about.is_empty()
                            && !refused.iter().flatten().any(|w| about.contains(w));
                        return Some(if refused.is_empty() || another {
                            yes
                        } else {
                            Wish::No
                        });
                    }
                    _ => {}
                }
            }
        }
    }
    (not_installed || !refused.is_empty()).then_some(Wish::No)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_he_wants_is_told_from_what_is_said_about_it() {
        let yes = Some(true);
        for (text, wants) in [
            ("find out which version is the latest and download it", yes),
            ("start downloading the ISO", yes),
            ("see if you can download the manual", yes),
            ("save report.pdf", yes),
            ("write a letter and save it", yes),
            ("tomorrow at 7:30 pm download the news", yes),
            ("get rid of the file", None),
            ("how do I find and download files", None),
            ("he said I need to download it", None),
            ("get me the program he told me about", None),
            ("the caller wants me to download it", None),
            ("save this time for me", None),
            ("put it on my desktop", None),
            ("cancel that download", Some(false)),
        ] {
            let said = download(text, &[text]).map(|w| w != Wish::No);
            assert_eq!(said, wants, "{text}");
        }
    }
}
