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
//! Words that only say where, how or which ("do that here", "use Chrome") go on
//! with what he asked for a moment ago though we asked nothing ([`follow`]), and
//! keep the download he asked for; nothing else of it.
//!
//! What our question offered ("Shall I do it in the background?") counts only
//! after a plain yes. The newest words win: "not in the background" ends an
//! earlier wish for it.

mod answer;
mod download;
mod follow;
mod naming;
mod orders;
mod place;
mod pointing;
mod redirect;
mod stop;
mod time;
mod whereabouts;

use crate::action::risk::{Consent, names_remote_access};
use crate::event::WorkerId;
use crate::session::{Carried, Exchange};
use download::Wish;
use place::sentences;
pub use redirect::stops_the_background;
pub(super) use redirect::{brings_here, calls_off, names_a_background_stop};
use std::time::{Duration, Instant};
pub use whereabouts::Where;

/// How many questions back a request still goes on.
const MAX_QUESTIONS: usize = 3;
/// How long a question of ours waits for its answer.
pub(super) const ANSWER_FOR: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, PartialEq)]
enum Words {
    His(String),
    /// Our question, which he answered with a plain yes.
    Agreed(String),
    /// His request, carried here from another turn: it may quote a question of
    /// ours, so nothing but the task is read out of it.
    Task(String),
}

impl Words {
    fn text(&self) -> &str {
        let (Self::His(text) | Self::Agreed(text) | Self::Task(text)) = self;
        text
    }
}

/// A turn's words, for [`Tool::run_for`](crate::traits::Tool::run_for).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    /// The assistant whose turn it is (0: the one he talks to).
    pub worker: WorkerId,
    /// What he said and agreed to, newest first.
    words: Vec<Words>,
    /// How many of `words` are about the task now running: the older ones he
    /// said for one that was finished, or before he asked for something new.
    /// A download asked for there is not asked for here.
    this_task: usize,
    /// How many of `words` make up the request to do now: as `this_task`, but
    /// an answer that only goes on with it ("yes, and download it") keeps it.
    request: usize,
    /// It answers the question of a task that ran in the background.
    from_background: bool,
    /// What the task whose question he answers was allowed.
    inherited: Consent,
    /// Every question of ours he answered, whatever it offered, with how many
    /// of `words` came after it.
    questions: Vec<(usize, String)>,
    /// The turn has begun to work on his screen.
    on_his_screen: bool,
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
        let (mut this_task, mut whole) = (None, None);
        let (mut reply, mut at) = (request, began);
        let went_on = Self::goes_on_from(request, history, began);
        for before in history.iter().rev().take(MAX_QUESTIONS) {
            let Some(question) = &before.question else {
                break;
            };
            if at.saturating_duration_since(before.ended) > ANSWER_FOR
                || !answer::answers(reply, &question.text)
            {
                break;
            }
            let (closed, anew) = (answer::closes(&question.text), answer::asks_anew(reply));
            if closed || anew {
                this_task.get_or_insert(words.len());
            }
            if closed || anew && !pointing::goes_on(reply) {
                whole.get_or_insert(words.len());
            }
            questions.push((words.len(), question.text.clone()));
            if question.last && answer::is_yes(reply) {
                words.push(Words::Agreed(question.text.clone()));
            }
            if before.background {
                from_background = true;
                if this_task.is_none() {
                    inherited = before.consent;
                }
                break;
            }
            words.extend(before.said.iter().rev().cloned().map(Words::His));
            if let Some(task) = &before.task {
                words.push(Words::Task(task.text.clone()));
                if this_task.is_none() {
                    inherited = task.consent;
                }
                break;
            }
            let Some(first) = before.said.first() else {
                break;
            };
            (reply, at) = (first, before.began);
        }
        if questions.is_empty() {
            inherited = went_on;
        }
        Self {
            worker,
            this_task: this_task.unwrap_or(words.len()),
            request: whole.unwrap_or(words.len()),
            words,
            from_background,
            inherited,
            questions,
            on_his_screen: false,
        }
    }

    /// What he allowed the request before `request`, when that only says where,
    /// how or which about it. Never one he stopped or that failed.
    fn goes_on_from(request: &str, history: &[Exchange], began: Instant) -> Consent {
        let Some((before, earlier)) = history.split_last() else {
            return Consent::NONE;
        };
        let soon = began.saturating_duration_since(before.ended) <= ANSWER_FOR;
        let closed = before.question.as_ref();
        let closed = closed.is_some_and(|q| answer::closes(&q.text));
        let recent = history.iter().rev().take(MAX_QUESTIONS);
        let asked_for: Vec<String> = recent
            .flat_map(|e| e.said.iter().chain(e.task.iter().map(|t| &t.text)))
            .flat_map(|text| words(text))
            .collect();
        if !before.finished || !soon || closed || !follow::goes_on_with_it(request, &asked_for) {
            return Consent::NONE;
        }
        if before.background {
            return before.consent;
        }
        let Some((first, heard)) = before.said.split_first() else {
            return before.task.as_ref().map_or(Consent::NONE, |t| t.consent);
        };
        let asked = match &before.task {
            Some(task) => Self::moved(0, task, first, heard),
            // Its own words may go on with the one before it, and so on.
            None => Self::at(0, first, heard, earlier, before.began),
        };
        asked.consent()
    }

    /// The words of a turn for `task`, which he brought to his screen with
    /// `said`: they come after the task and win over it.
    pub(crate) fn moved(worker: WorkerId, task: &Carried, said: &str, heard: &[String]) -> Self {
        let mut asked = Self::at(worker, said, heard, &[], Instant::now());
        asked.words.push(Words::Task(task.text.clone()));
        asked.this_task = asked.words.len();
        asked.request = asked.words.len();
        asked.inherited = task.consent;
        asked
    }

    /// The same, for a turn that has (or has not) begun to work on his screen.
    pub(crate) fn on_his_screen(mut self, begun: bool) -> Self {
        self.on_his_screen = begun;
        self
    }

    /// The turn has begun to work on his screen: it ends there too.
    pub fn is_on_his_screen(&self) -> bool {
        self.on_his_screen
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
                Words::Task(_) => None,
            })
            .unwrap_or(self.from_background)
    }

    /// Whether his wish for the background ([`wants_background`](Self::wants_background))
    /// holds. Where the assistant may choose the place (`chooses`), a plain "on
    /// my screen" or "here" said since ends it; "show me when it's done" does not.
    pub fn keeps_background(&self, chooses: bool) -> bool {
        let since = self.words.iter().take_while(|w| match w {
            Words::His(text) => place::background(text) != Some(true),
            Words::Agreed(question) => !place::offers_background(question),
            Words::Task(_) => true,
        });
        let taken_back = |w: &Words| matches!(w, Words::His(t) if pointing::says_here(t));
        self.wants_background() && !(chooses && since.into_iter().any(taken_back))
    }

    /// A tool for remote access is named in what he said or answered.
    pub fn names_remote_access(&self) -> bool {
        let said = self.words.iter().map(Words::text);
        said.chain(self.questions.iter().map(|(_, q)| q.as_str()))
            .any(names_remote_access)
    }

    /// He asked for a download in this task ([`consent`](Self::consent)).
    pub fn wants_download(&self) -> bool {
        self.consent().download
    }

    /// What his words allow without another question: a download he asked for
    /// in this task, or said a plain yes to when we offered it, and did not take
    /// back since. Looking something up is not asking for a download; a request
    /// for a remote-access tool is never one (SPEC §5.4). The words of a task
    /// the model worded are not his ([`is_model_worded`](super::is_model_worded)).
    pub fn consent(&self) -> Consent {
        if super::is_model_worded(self.worker) || self.names_remote_access() {
            return Consent::NONE;
        }
        let words = &self.words[..self.this_task];
        let around: Vec<&str> = words
            .iter()
            .filter(|w| !matches!(w, Words::Task(_)))
            .map(Words::text)
            .collect();
        let task = words.iter().find_map(|w| match w {
            Words::Task(task) => Some(task.as_str()),
            _ => None,
        });
        let said = words.iter().find_map(|w| match w {
            // "Stop, do it here" ends no download: it goes on, here.
            Words::His(text) if brings_here(text, task.unwrap_or("")) => None,
            Words::His(text) => download::download(text, &around),
            Words::Agreed(question) => download::offers_download(question, &around),
            Words::Task(_) => None,
        });
        match said {
            Some(Wish::Yes { program }) => Consent {
                download: true,
                program,
            },
            Some(Wish::No) => Consent::NONE,
            None => self.inherited,
        }
    }

    /// He named a time or asked to schedule, and did not say "now" since: it
    /// is not for this moment.
    pub fn names_a_time(&self) -> bool {
        self.words
            .iter()
            .filter(|w| !matches!(w, Words::Task(_)))
            .find_map(|w| {
                let text = w.text();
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
/// Speech to text may write "back ground".
fn words(text: &str) -> Vec<String> {
    let mut words = split(text);
    while let Some(at) = find(&words, "back ground") {
        words.splice(at..at + 2, ["background".to_string()]);
    }
    words
}

fn split(text: &str) -> Vec<String> {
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
mod download_doubt_tests;
#[cfg(test)]
mod download_tests;
#[cfg(test)]
mod follow_tests;
#[cfg(test)]
mod redirect_tests;
#[cfg(test)]
mod stop_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod where_doubt_tests;
#[cfg(test)]
mod where_review_tests;
#[cfg(test)]
mod where_tests;
