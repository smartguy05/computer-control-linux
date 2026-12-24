//! Whether words ask for the background, or refuse it.

use super::{QUESTIONS, find, has, words};

/// Ways to say it, anywhere in a request.
const BACKGROUND: [&str; 9] = [
    "in the background",
    "in background",
    "background task",
    "background job",
    "behind the scenes",
    "meanwhile",
    "in parallel",
    "at the same time",
    "simultaneously",
];

/// Ways to refuse it without a "not".
const HERE: [&str; 7] = [
    "do it on my screen",
    "do it here",
    "do that here",
    "do this here",
    "in the foreground",
    "in front of me",
    "where i can see",
];

/// A no to what follows it in the same clause.
const NOT: [&str; 12] = [
    "not",
    "don't",
    "dont",
    "never",
    "without",
    "no",
    "nor",
    "shouldn't",
    "stop",
    "forget",
    "avoid",
    "cannot",
];

/// How a question of ours offers to do something.
const OFFERS: [&str; 10] = [
    "shall i",
    "should i",
    "may i",
    "can i",
    "do you want",
    "would you like",
    "want me",
    "is it okay if i",
    "is it ok if i",
    "is it all right if i",
];

/// The clauses of `text` in words, so a "don't" in one is not read into
/// another ("don't open it, download it in the background").
pub(super) fn clauses(text: &str) -> Vec<Vec<String>> {
    sentences(text).into_iter().flatten().collect()
}

/// The sentences of `text`, each as its clauses in words.
pub(super) fn sentences(text: &str) -> Vec<Vec<Vec<String>>> {
    // A dot inside a word ends nothing ("freebsd.org", "report.pdf").
    let chars: Vec<char> = text.chars().collect();
    let letter = |i: Option<usize>| {
        i.and_then(|i| chars.get(i))
            .is_some_and(|c| c.is_alphanumeric())
    };
    let text: String = chars
        .iter()
        .enumerate()
        .map(|(i, &c)| match c {
            '.' if letter(i.checked_sub(1)) && letter(Some(i + 1)) => ' ',
            c => c,
        })
        .collect();
    text.split(['.', '!', '?', '…', '\n'])
        .map(clauses_of)
        .filter(|s| !s.is_empty())
        .collect()
}

/// The clauses of one sentence.
fn clauses_of(sentence: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    for part in sentence.split([',', ';', '—']) {
        let mut clause = Vec::new();
        for word in words(part) {
            if word == "but" {
                out.push(std::mem::take(&mut clause));
            } else {
                clause.push(word);
            }
        }
        out.push(clause);
    }
    out.retain(|c| !c.is_empty());
    out
}

/// Whether the words before the background is named turn it down.
fn turned_down(before: &[String]) -> bool {
    turned_down_by(before, |w| NOT.contains(&w))
}

/// A no in any form: [`NOT`], "didn't", "wont", "nobody".
pub(super) fn denies(word: &str) -> bool {
    const BARE: [&str; 13] = [
        "cant", "wont", "didnt", "doesnt", "isnt", "wasnt", "arent", "havent", "hasnt", "wouldnt",
        "couldnt", "shouldnt", "nobody",
    ];
    NOT.contains(&word) || word.ends_with("n't") || BARE.contains(&word)
}

/// [`turned_down`], with what counts as a no given.
pub(super) fn turned_down_by(before: &[String], is_no: fn(&str) -> bool) -> bool {
    let near = &before[before.len().saturating_sub(4)..];
    if ["instead of", "rather than"].iter().any(|p| has(near, p)) {
        return true;
    }
    before.iter().enumerate().any(|(i, w)| {
        // "Don't forget to do it in the background" asks for it.
        let next = before.get(i + 1).map(String::as_str);
        let doubled = matches!(next, Some("forget" | "worry" | "mind" | "stop"));
        let after_no = i > 0 && is_no(&before[i - 1]);
        is_no(w) && !doubled && !after_no
    })
}

/// What one clause says about it.
fn clause(w: &[String]) -> Option<bool> {
    if let Some(at) = BACKGROUND.iter().filter_map(|p| find(w, p)).min() {
        return Some(!turned_down(&w[..at]));
    }
    // "No background, please", "forget the background".
    let bare = w
        .iter()
        .position(|w| w == "background")
        .is_some_and(|at| at <= 2 && w.len() <= at + 2 && turned_down(&w[..at]));
    (bare || HERE.iter().any(|p| has(w, p))).then_some(false)
}

/// Whether `text` asks for work in the background, wherever it says so
/// ("download that in the background for me, then …"), or refuses it
/// (`Some(false)`: "not in the background", "do it here"). Its last word on
/// it counts. Wider than [`route`](crate::workers::route), which moves a
/// request there by itself: this only lets the assistant he talks to do it,
/// once it knows what he means.
pub(super) fn background(text: &str) -> Option<bool> {
    let asks = words(text)
        .first()
        .is_some_and(|f| QUESTIONS.contains(&f.as_str()));
    clauses(text)
        .iter()
        .rev()
        .find_map(|c| clause(c))
        .filter(|wanted| !(asks && *wanted))
}

/// Whether our `question` offers to do one thing.
pub(super) fn offers(question: &str) -> bool {
    let w = words(question);
    OFFERS.iter().any(|p| has(&w, p)) && !w.iter().any(|w| w == "or")
}

/// Whether our `question` offers it: a yes to "here or in the background?"
/// or to a question about something else says nothing.
pub(super) fn offers_background(question: &str) -> bool {
    offers(question) && clauses(question).iter().rev().find_map(|c| clause(c)) == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wish_and_a_refusal() {
        for yes in [
            "can you download the Fedora ISO in the background and tell me when it's there",
            "Run a background task that compares flights, please",
            "book a table, meanwhile play music",
            "find flights to Denver behind the scenes please",
            "don't open it, download it in the background",
            "don't forget to do it in the background",
            "not here, in the background",
            "not here but in the background",
            "do it in the background and don't tell me",
            "instead of waiting, do it in the background",
        ] {
            assert_eq!(background(yes), Some(true), "{yes}");
        }
        for no in [
            "Download FreeBSD here, not in the background",
            "Don't do it in the background, show me",
            "Don’t do it in the background",
            "please do not run that in the background",
            "never in the background",
            "do it on my screen instead of in the background",
            "I'd like to see it rather than have it in the background",
            "in the background. No, not in the background",
            "no background please",
            "forget the background",
            "download it in the background, actually do it here",
        ] {
            assert_eq!(background(no), Some(false), "{no}");
        }
        for neither in [
            "what is in the background of this picture?",
            "who's in the background",
            "change my desktop background to blue",
            "download the Fedora ISO",
            "",
        ] {
            assert_eq!(background(neither), None, "{neither}");
        }
    }

    #[test]
    fn an_offer_is_one_way_and_ours() {
        for yes in [
            "Shall I do it in the background?",
            "It is big: do you want me to do that in the background?",
        ] {
            assert!(offers_background(yes), "{yes}");
        }
        for no in [
            "The article asks: do apps run in the background?",
            "Shall I do it here or in the background?",
            "Shall I open it?",
            "Shall I do it here, not in the background?",
        ] {
            assert!(!offers_background(no), "{no}");
        }
    }
}
