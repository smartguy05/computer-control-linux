//! What the user's own words mean for problem reports, matched locally (never
//! by a model): a direct request for a report ("report a problem", "tell
//! Anthony it's broken", "it's gone wrong, tell Anthony about this"), a
//! complaint ("that didn't work", "it's stuck") and two requests that are the
//! same one. When unsure, words are an ordinary request: "report on the
//! weather", "tell Anthony I'll be late" and "nothing happened in the news
//! today" go to the assistant as usual.

pub use super::complaints::{is_complaint, is_whole_complaint};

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
    "report the issue",
    "report this issue",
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
    // "report this to Anthony", "send Anthony a report".
    let sends: Vec<String> = people.iter().flat_map(|p| to_helper(p)).collect();
    if sends.contains(&said) {
        return true;
    }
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
            || sends.contains(&tail)
            || tells.iter().any(|tell| {
                tail == *tell
                    || tail
                        .strip_prefix(&format!("{tell} "))
                        .is_some_and(|r| ABOUT.contains(&r))
            });
        asks && is_whole_complaint(&words[..at].join(" "))
    })
}

/// "report this to <p>", "send <p> a report": a request outright, aimed at
/// the helper (never at anyone else: "report it to the police").
fn to_helper(p: &str) -> Vec<String> {
    let mut out: Vec<String> = ["this", "it", "that", "this problem", "the problem"]
        .iter()
        .map(|what| format!("report {what} to {p}"))
        .collect();
    out.push(format!("send {p} a report"));
    out.push(format!("send {p} a problem report"));
    out
}

/// Words that refuse.
const NEGATIONS: &[&str] = &["no", "not", "don't", "dont", "never", "won't", "nope"];

/// Words for sending the report itself.
const SENDING: &[&str] = &["send", "sending", "sent", "tell", "report", "file"];

/// Words for the picture alone.
const PICTURE: &[&str] = &[
    "picture",
    "pictures",
    "photo",
    "photos",
    "screenshot",
    "screen",
    "image",
];

/// Whether an answer to the picture question takes back the whole report
/// ("no, don't send anything", "don't tell him", "send nothing"), not just
/// the picture ("no, don't send a picture"). When unsure it is not: that
/// answer is then a no to the picture, and only the note goes.
pub fn refuses_sending(text: &str) -> bool {
    let said = normalize(text);
    let words: Vec<&str> = said.split(' ').filter(|w| !w.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let negated = has(NEGATIONS) || said.contains("do not");
    has(&["nothing", "anything", "none", "nobody"]) || (negated && has(SENDING) && !has(PICTURE))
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
pub(super) fn normalize(text: &str) -> String {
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
