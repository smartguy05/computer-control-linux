//! What the user's own words mean for problem reports, matched locally (never
//! by a model): a direct request for a report ("report a problem", "tell
//! Anthony it's broken"), a complaint ("that didn't work") and two requests
//! that are the same one. When unsure, words are an ordinary request: "report
//! on the weather" and "tell Anthony I'll be late" go to the assistant as usual.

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

/// Ways of asking for a report outright.
const DIRECT: &[&str] = &[
    "report a problem",
    "report the problem",
    "report a bug",
    "report the bug",
    "report an issue",
    "send a bug report",
    "send a problem report",
    "file a bug report",
    "file a problem report",
];

/// "It's broken" and its kin, said with "tell <helper>".
const BROKEN: &[&str] = &[
    "it's broken",
    "it is broken",
    "this is broken",
    "something's broken",
    "something is broken",
    "something's wrong",
    "something is wrong",
    "it's not working",
    "it is not working",
    "it isn't working",
    "this isn't working",
    "this is not working",
    "there's a problem",
    "there is a problem",
];

/// Whether `text` asks for a problem report. `helper` is `report.helper_name`
/// (may be empty); "my grandson" and "my helper" always work too. Only a
/// (nearly) whole sentence counts: any other words make it an ordinary request.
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
    tells.iter().any(|tell| {
        BROKEN.iter().any(|b| {
            [
                format!("{tell} {b}"),
                format!("{tell} that {b}"),
                format!("{b} {tell}"),
                format!("{b} please {tell}"),
                format!("{b} so {tell}"),
            ]
            .iter()
            .any(|form| strip_trailing_please(&said) == form)
        })
    })
}

/// Complaints, as whole words anywhere in what was said.
const COMPLAINTS: &[&str] = &[
    "didn't work",
    "did not work",
    "doesn't work",
    "does not work",
    "not right",
    "that's wrong",
    "that is wrong",
    "it's wrong",
    "that's not it",
    "it's broken",
    "it is broken",
    "that's broken",
    "this is broken",
    "keep getting it wrong",
    "keeps getting it wrong",
    "got it wrong",
    "isn't working",
    "is not working",
    "not working",
    "wrong again",
];

/// Whether `text` says something went wrong ("that didn't work", "it's broken").
pub fn is_complaint(text: &str) -> bool {
    let said = format!(" {} ", normalize(text));
    COMPLAINTS.iter().any(|c| said.contains(&format!(" {c} ")))
}

/// Words that may go with a complaint without making it a request.
const COMPLAINT_FILLERS: &[&str] = &[
    "that", "this", "it", "it's", "that's", "oh", "no", "nope", "sorry", "still", "again", "just",
    "you", "i", "think", "really", "at", "all", "well", "hmm", "um", "uh", "dear", "hey", "ok",
    "okay", "is", "was", "please",
];

/// Whether `text` is nothing but a complaint ("that didn't work", "no, that's
/// wrong"): a complaint with other words ("my printer isn't working, can you
/// help", "it didn't work, try again") is an ordinary request.
pub fn is_whole_complaint(text: &str) -> bool {
    let said = format!(" {} ", normalize(text));
    let Some(found) = COMPLAINTS
        .iter()
        .filter(|c| said.contains(&format!(" {c} ")))
        .max_by_key(|c| c.len())
    else {
        return false;
    };
    let rest = said.replacen(&format!(" {found} "), " ", 1);
    rest.split_whitespace()
        .all(|w| COMPLAINT_FILLERS.contains(&w) || is_complaint(w))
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
mod tests {
    use super::*;

    #[test]
    fn direct_requests_are_recognised() {
        for text in [
            "report a problem",
            "Report a problem.",
            "please report a problem",
            "I want to report a problem",
            "can you report a problem",
            "report a bug",
            "send a bug report",
            "Could you send a bug report?",
            "tell Anthony it's broken",
            "Tell Anthony something is wrong.",
            "tell anthony it's not working",
            "let Anthony know it's broken",
            "something is wrong, tell my grandson",
            "Something's wrong. Tell my grandson.",
            "tell my helper it's broken",
        ] {
            assert!(is_report_request(text, "Anthony"), "{text:?}");
        }
    }

    #[test]
    fn ordinary_requests_are_not_hijacked() {
        for text in [
            "report on the weather",
            "write a report about the problem with the economy",
            "send a report to my boss",
            "report a problem with my order to Amazon",
            "tell Anthony I'll be late",
            "tell Anthony happy birthday",
            "tell my grandson I love him",
            "email Anthony and tell him it's broken",
            "what's wrong with my printer",
            "find a bug spray",
            "is something wrong with the weather today",
            "",
        ] {
            assert!(!is_report_request(text, "Anthony"), "{text:?}");
        }
    }

    #[test]
    fn without_a_helper_name_only_the_general_words_work() {
        assert!(is_report_request("report a problem", ""));
        assert!(is_report_request("tell my grandson it's broken", ""));
        assert!(!is_report_request("tell Anthony it's broken", ""));
        assert!(
            !is_report_request("tell it's broken", ""),
            "an empty name matches nothing"
        );
        assert!(is_report_request("tell Sam it's broken", "Sam"));
    }

    #[test]
    fn complaints_are_recognised() {
        for text in [
            "that didn't work",
            "That did not work.",
            "it didn't work",
            "that's not right",
            "that's wrong",
            "it's broken",
            "you keep getting it wrong",
            "this isn't working",
            "it's not working",
        ] {
            assert!(is_complaint(text), "{text:?}");
        }
        for text in [
            "open my email",
            "make it work like before",
            "what's the right way to cook rice",
            "is the shop open",
            "",
        ] {
            assert!(!is_complaint(text), "{text:?}");
        }
    }

    #[test]
    fn only_a_whole_complaint_is_nothing_but_a_complaint() {
        for text in [
            "that didn't work",
            "That's not right.",
            "no, that's wrong",
            "you keep getting it wrong",
            "this isn't working",
            "it's still not working",
            "oh no it didn't work again",
        ] {
            assert!(is_whole_complaint(text), "{text:?}");
        }
        for text in [
            "My printer isn't working, can you help me fix it?",
            "It didn't work, try again please",
            "that's not right, the blue one",
            "the sound is not working on my computer",
            "open my email",
            "",
        ] {
            assert!(!is_whole_complaint(text), "{text:?}");
        }
    }

    #[test]
    fn the_same_request_said_again_matches() {
        assert!(same_request("open my email", "Open my email."));
        assert!(same_request("open my email", "open my email please"));
        assert!(same_request("Open my e-mail", "open my email"));
        assert!(same_request("can you open my email", "open my email again"));
        assert!(!same_request("open my email", "open my calendar"));
        assert!(!same_request("open my email", "close my email"));
        assert!(!same_request("", ""));
    }
}
