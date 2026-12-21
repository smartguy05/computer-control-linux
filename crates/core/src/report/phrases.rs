//! What the user's own words mean for problem reports, matched locally (never
//! by a model): a direct request for a report ("report a problem", "tell
//! Anthony it's broken", "it's gone wrong, tell Anthony about this"), a
//! complaint ("that didn't work", "it's stuck") and two requests that are the
//! same one. When unsure, words are an ordinary request: "report on the
//! weather", "tell Anthony I'll be late" and "nothing happened in the news
//! today" go to the assistant as usual.

use std::collections::HashSet;

/// Words said before a request that do not change it.
const LEAD_FILLERS: &[&str] = &[
    "please",
    "i want to",
    "i'd like to",
    "i would like to",
    "can you",
    "could you",
    "would you",
    "will you",
    "can you please",
    "could you please",
    "hey",
    "ok",
    "okay",
    "oh",
    "now",
];

/// Ways of asking for a report outright, whole.
const DIRECT: &[&str] = &[
    "report a problem",
    "report the problem",
    "report this problem",
    "report a bug",
    "report the bug",
    "report an issue",
    "report this",
    "report it",
    "report that",
    "send a report",
    "send a bug report",
    "send a problem report",
    "file a bug report",
    "file a problem report",
];

/// What may follow "tell <helper>" instead of the trouble itself.
const ABOUT: &[&str] = &[
    "about this",
    "about it",
    "about that",
    "about the problem",
    "about this problem",
    "about the trouble",
];

/// Words between the trouble and "tell <helper>" ("it's broken, so can you
/// tell Anthony").
const CONNECTIVES: &[&str] = &[
    "so", "please", "can", "could", "would", "will", "you", "and", "then", "just", "go", "ahead",
];

/// Whether `text` asks for a problem report. `helper` is `report.helper_name`
/// (may be empty); "my grandson" and "my helper" always work too. Only a
/// (nearly) whole sentence counts, of one of these shapes: a request outright
/// ("report this", "send a report"); "tell <helper> [that] <trouble>" or
/// "tell <helper> about this"; or "<trouble>, [so / can you] tell <helper>
/// [about it]" or "<trouble>, report it". The trouble must be nothing but a
/// complaint ([`is_whole_complaint`]): any other words make it an ordinary
/// request ("tell Anthony I'll be late", "tell Anthony about the party").
pub fn is_report_request(text: &str, helper: &str) -> bool {
    let said = strip_fillers(&normalize(text));
    if said.is_empty() {
        return false;
    }
    if DIRECT.contains(&said.as_str()) {
        return true;
    }
    let mut people = vec!["my grandson".to_string(), "my helper".to_string()];
    let helper = normalize(helper);
    if !helper.is_empty() {
        people.push(helper);
    }
    let tells: Vec<String> = people
        .iter()
        .flat_map(|p| [format!("tell {p}"), format!("let {p} know")])
        .collect();
    // "tell Anthony [that] it's broken", "tell Anthony about this".
    for tell in &tells {
        if let Some(rest) = said.strip_prefix(&format!("{tell} ")) {
            let trouble = rest.strip_prefix("that ").unwrap_or(rest);
            if ABOUT.contains(&rest) || is_whole_complaint(trouble) {
                return true;
            }
        }
    }
    // "it's broken, tell Anthony [about it]", "that didn't work, report it".
    let words: Vec<&str> = said.split(' ').collect();
    (1..words.len()).any(|at| {
        let tail = words[at..]
            .iter()
            .skip_while(|w| CONNECTIVES.contains(w))
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
        let asks = DIRECT.contains(&tail.as_str())
            || tells.iter().any(|tell| {
                tail == *tell
                    || tail
                        .strip_prefix(&format!("{tell} "))
                        .is_some_and(|r| ABOUT.contains(&r))
            });
        asks && is_whole_complaint(&words[..at].join(" "))
    })
}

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
    "wrong again",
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
    "failed",
    "stuck",
    "frozen",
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

/// Whether `text` says something went wrong ("that didn't work", "it's
/// broken"; "it's stuck" only on its own).
pub fn is_complaint(text: &str) -> bool {
    contains_any(text, COMPLAINTS) || is_whole_complaint(text)
}

/// Whether `text` holds one of `phrases` as whole words.
fn contains_any(text: &str, phrases: &[&str]) -> bool {
    let said = format!(" {} ", normalize(text));
    phrases.iter().any(|c| said.contains(&format!(" {c} ")))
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
];

/// Whether `text` is nothing but a complaint ("that didn't work", "no, that's
/// wrong", "it's stuck"): a complaint with other words ("my printer isn't
/// working, can you help", "it didn't work, try again") is an ordinary request.
pub fn is_whole_complaint(text: &str) -> bool {
    let said = format!(" {} ", normalize(text));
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
    !found(&said).is_empty() && covered(&said, &found, &mut HashSet::new())
}

/// Words that do not make a request a different one.
const SOFT: &[&str] = &[
    "please", "again", "can", "could", "would", "will", "you", "hey", "ok", "okay", "now", "just",
    "for", "me",
];

/// Whether two requests are the same one, said again ("Open my email." and
/// "open my email please").
pub fn same_request(a: &str, b: &str) -> bool {
    let core = |t: &str| -> Vec<String> {
        normalize(t)
            .split(' ')
            .filter(|w| !w.is_empty() && !SOFT.contains(w))
            .map(str::to_string)
            .collect()
    };
    let (a, b) = (core(a), core(b));
    !a.is_empty() && a == b
}

/// Lower case, curly apostrophes made straight, hyphens joined ("e-mail" →
/// "email"), other punctuation to spaces, spaces collapsed.
fn normalize(text: &str) -> String {
    let mapped: String = text
        .chars()
        .filter(|c| *c != '-')
        .map(|c| match c {
            '\u{2019}' | '\u{2018}' => '\'',
            c if c.is_alphanumeric() || c == '\'' => c.to_ascii_lowercase(),
            _ => ' ',
        })
        .collect::<String>()
        .to_lowercase();
    mapped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `said` without the polite words in front ("please", "can you").
fn strip_fillers(said: &str) -> String {
    let mut rest = said.to_string();
    loop {
        let before = rest.clone();
        for f in LEAD_FILLERS {
            if let Some(r) = rest.strip_prefix(&format!("{f} ")) {
                rest = r.to_string();
            }
        }
        if rest == before {
            return strip_trailing_please(&rest).to_string();
        }
    }
}

fn strip_trailing_please(said: &str) -> &str {
    said.strip_suffix(" please").unwrap_or(said)
}

#[cfg(test)]
#[path = "phrases_tests.rs"]
mod tests;
