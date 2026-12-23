//! What the user himself asked for in the turn now running, for the tools
//! whose use must follow from HIS words: starting a background task now, and
//! scheduling one (B3). A tool's arguments are the model's; these words are
//! not.
//!
//! A request answered by a clarifying question goes on in his answer: "find
//! the BSD ISO in the background" / "Do you mean FreeBSD?" / "yes" is one
//! request, so the words before the question count too. Only when he really
//! answers it ([`answer::answers`]) within [`ANSWER_FOR`], [`MAX_QUESTIONS`]
//! back at most; a no, a stop, another topic or a stopped turn ends the
//! request with everything he said in it. How an exchange ended is recorded
//! ([`Exchange`]), never read out of the history's text.
//!
//! What our question offered ("Shall I do it in the background?") counts only
//! after a plain yes. The newest words win: "not in the background" ends an
//! earlier wish for it.

mod answer;
mod download;
mod place;
mod time;

use crate::action::risk::{Consent, names_remote_access};
use crate::event::WorkerId;
use crate::session::Exchange;
use std::time::{Duration, Instant};

/// How many questions back a request still goes on.
const MAX_QUESTIONS: usize = 3;
/// How long a question of ours waits for its answer.
pub(super) const ANSWER_FOR: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, PartialEq)]
enum Words {
    His(String),
    /// Our question, which he answered with a plain yes.
    Agreed(String),
}

/// A turn's words, for [`Tool::run_for`](crate::traits::Tool::run_for).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    /// The assistant whose turn it is (0: the one he talks to).
    pub worker: WorkerId,
    /// What he said and agreed to, newest first.
    words: Vec<Words>,
    /// It answers the question of a task that ran in the background.
    from_background: bool,
    /// What the task whose question he answers was allowed.
    inherited: Consent,
    /// Every question of ours he answered, whatever it offered.
    questions: Vec<String>,
}

impl Asked {
    /// The words of a turn that begins now; see [`at`](Self::at).
    pub fn new(worker: WorkerId, request: &str, heard: &[String], history: &[Exchange]) -> Self {
        Self::at(worker, request, heard, history, Instant::now())
    }

    /// The words of a turn for `request`, begun at `began`: `heard` while it
    /// ran, `history` the exchanges before it.
    pub fn at(
        worker: WorkerId,
        request: &str,
        heard: &[String],
        history: &[Exchange],
        began: Instant,
    ) -> Self {
        let mut words: Vec<Words> = Vec::new();
        let mut add = |text: &str| {
            if !text.trim().is_empty() {
                words.push(Words::His(text.trim().to_string()));
            }
        };
        heard.iter().rev().for_each(|h| add(h));
        add(request);
        let mut from_background = false;
        let mut inherited = Consent::default();
        let mut questions = Vec::new();
        let (mut reply, mut at) = (request, began);
        for before in history.iter().rev().take(MAX_QUESTIONS) {
            let Some(question) = &before.question else {
                break;
            };
            if at.saturating_duration_since(before.ended) > ANSWER_FOR
                || !answer::answers(reply, &question.text)
            {
                break;
            }
            if question.last && answer::is_yes(reply) {
                words.push(Words::Agreed(question.text.clone()));
            }
            questions.push(question.text.clone());
            if before.background {
                from_background = true;
                inherited = before.consent;
                break;
            }
            words.extend(before.said.iter().rev().cloned().map(Words::His));
            let Some(first) = before.said.first() else {
                break;
            };
            (reply, at) = (first, before.began);
        }
        Self {
            worker,
            words,
            from_background,
            inherited,
            questions,
        }
    }

    /// Whether his words are known at all (a lone step of a live voice
    /// session has none).
    pub fn is_known(&self) -> bool {
        !self.words.is_empty()
    }

    /// He asked for (or agreed to) work in the background, and did not take
    /// it back since.
    pub fn wants_background(&self) -> bool {
        self.words
            .iter()
            .find_map(|w| match w {
                Words::His(text) => place::background(text),
                Words::Agreed(question) => place::offers_background(question).then_some(true),
            })
            .unwrap_or(self.from_background)
    }

    /// He asked for a download in this task, or said a plain yes to our offer
    /// of one, and did not take it back since. Looking something up is not
    /// asking for a download; a request for a remote-access tool is never one
    /// (SPEC §5.4). The words of a task the model worded are not his
    /// ([`is_model_worded`](super::is_model_worded)).
    pub fn wants_download(&self) -> bool {
        if super::is_model_worded(self.worker) {
            return false;
        }
        let said = self.words.iter().map(|w| {
            let (Words::His(text) | Words::Agreed(text)) = w;
            text
        });
        if said
            .chain(&self.questions)
            .any(|text| names_remote_access(text))
        {
            return false;
        }
        self.words
            .iter()
            .find_map(|w| match w {
                Words::His(text) => download::download(text),
                Words::Agreed(question) => download::offers_download(question).then_some(true),
            })
            .unwrap_or(self.inherited.download)
    }

    /// What his words allow without another question.
    pub fn consent(&self) -> Consent {
        Consent {
            download: self.wants_download(),
        }
    }

    /// He named a time or asked to schedule, and did not say "now" since: it
    /// is not for this moment.
    pub fn names_a_time(&self) -> bool {
        self.words
            .iter()
            .find_map(|w| {
                let (Words::His(text) | Words::Agreed(text)) = w;
                if time::names_a_time(text) {
                    Some(true)
                } else {
                    time::says_now(text).then_some(false)
                }
            })
            .unwrap_or(false)
    }
}

/// Lower-case words; a clock time ("7:06") stays one, a possessive ("today's")
/// is not the word it is made of.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace('’', "'")
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, ':' | '\'')))
        .map(|w| w.trim_matches([':', '\'']).to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Where `phrase` begins in `words`.
fn find(words: &[String], phrase: &str) -> Option<usize> {
    let phrase: Vec<&str> = phrase.split(' ').collect();
    words
        .windows(phrase.len())
        .position(|w| w.iter().zip(&phrase).all(|(a, b)| a == b))
}

fn has(words: &[String], phrase: &str) -> bool {
    find(words, phrase).is_some()
}

/// Words that begin a question about what is there, not a task.
const QUESTIONS: [&str; 10] = [
    "what", "what's", "who", "who's", "where", "why", "how", "is", "are", "does",
];

/// Whether `body` opens with a time ("tomorrow, download …", "at 7:06
/// tonight …"): then it is not for now, wherever else it says to run.
pub(super) fn opens_with_a_time(body: &str) -> bool {
    const OPENERS: [&str; 14] = [
        "tomorrow", "tonight", "later", "at", "on", "in", "this", "next", "after", "around", "by",
        "every", "wait", "give",
    ];
    let w = words(body);
    w.first().is_some_and(|f| OPENERS.contains(&f.as_str()))
        && time::names_a_time(&w[..w.len().min(4)].join(" "))
}

#[cfg(test)]
mod download_tests;
#[cfg(test)]
mod tests;
