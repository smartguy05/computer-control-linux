//! What the user himself asked for in the turn now running, for the tools
//! whose use must follow from HIS words: starting a background task now, and
//! scheduling one (B3). A tool's arguments are the model's; these words are
//! not.
//!
//! A request answered by a clarifying question goes on in his answer: "find
//! the BSD ISO in the background" / "Do you mean FreeBSD?" / "yes" is one
//! request, so the words before the question count too (the last
//! [`MAX_QUESTIONS`] exchanges at most, each one a question of ours). What our
//! question itself offered ("Shall I do it in the background?") counts when
//! he did not turn it down.

use super::routing::is_for_later;
use crate::action::risk::Risk;
use crate::event::WorkerId;
use crate::session::{Answer, interpret};
use crate::traits::{ChatTurn, Role};

/// How many questions back a request still goes on.
const MAX_QUESTIONS: usize = 3;

/// A turn's words, for [`Tool::run_for`](crate::traits::Tool::run_for).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    /// The assistant whose turn it is (0: the one he talks to).
    pub worker: WorkerId,
    /// His own words: the request, what he said while it ran, and what he
    /// said before the questions it answers.
    said: Vec<String>,
    /// Our questions he did not turn down.
    offered: Vec<String>,
}

impl Asked {
    /// The words of a turn for `request`: `heard` while it ran, `history` the
    /// exchanges before it.
    pub fn new(worker: WorkerId, request: &str, heard: &[String], history: &[ChatTurn]) -> Self {
        let mut said = vec![request.trim().to_string()];
        let mut offered = Vec::new();
        for exchange in history.rchunks(2).take(MAX_QUESTIONS) {
            let [user, ours] = exchange else { break };
            if user.role != Role::User || ours.role != Role::Assistant || !ours.text.contains('?') {
                break;
            }
            let answer = said.last().map_or("", String::as_str);
            if !matches!(interpret(answer, Risk::Normal), Answer::Skip | Answer::Stop) {
                offered.push(ours.text.clone());
            }
            said.push(user.text.trim().to_string());
        }
        said.extend(heard.iter().map(|h| h.trim().to_string()));
        said.retain(|s| !s.is_empty());
        Self {
            worker,
            said,
            offered,
        }
    }

    /// Whether his words are known at all (a lone step of a live voice
    /// session has none).
    pub fn is_known(&self) -> bool {
        !self.said.is_empty()
    }

    fn any(&self, of: impl Fn(&str) -> bool) -> bool {
        self.said.iter().chain(&self.offered).any(|s| of(s))
    }

    /// He asked for (or agreed to) work in the background.
    pub fn wants_background(&self) -> bool {
        self.any(mentions_background)
    }

    /// He named a time, or asked to schedule.
    pub fn names_a_time(&self) -> bool {
        self.any(names_a_time)
    }

    /// He asked for it later or again and again ("every morning …", "in 20
    /// minutes …"), so it must not start now.
    pub fn is_for_later(&self) -> bool {
        self.said.iter().any(|s| is_for_later(s))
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

fn has(words: &[String], phrase: &str) -> bool {
    let phrase: Vec<&str> = phrase.split(' ').collect();
    words
        .windows(phrase.len())
        .any(|w| w.iter().zip(&phrase).all(|(a, b)| a == b))
}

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

/// Words that begin a question about what is there, not a task.
const QUESTIONS: [&str; 10] = [
    "what", "what's", "who", "who's", "where", "why", "how", "is", "are", "does",
];

/// Whether `text` asks for work in the background, wherever it says so
/// ("download that in the background for me, then …"). Wider than
/// [`route`](super::route), which moves a request there by itself: this only
/// lets the assistant he talks to do it, once it knows what he means.
fn mentions_background(text: &str) -> bool {
    let w = words(text);
    BACKGROUND.iter().any(|p| has(&w, p))
        && !w.first().is_some_and(|f| QUESTIONS.contains(&f.as_str()))
}

const NUMBERS: [&str; 24] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "fifteen", "twenty", "thirty", "forty", "fifty", "sixty", "half", "quarter", "a",
    "an", "few", "couple",
];

fn is_number(w: &str) -> bool {
    NUMBERS.contains(&w) || w.parse::<u32>().is_ok()
}

/// "7:06", "7pm", "7" to "24", "706", "seven".
fn is_clock(w: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.len() <= 2 && s.chars().all(|c| c.is_ascii_digit());
    if let Some((h, m)) = w.split_once(':') {
        return digits(h) && digits(m);
    }
    if let Some(h) = w.strip_suffix("am").or_else(|| w.strip_suffix("pm")) {
        return digits(h);
    }
    match w.parse::<u32>() {
        Ok(n) => n <= 24 || (100..=2359).contains(&n) && n % 100 < 60,
        Err(_) => NUMBERS[..20].contains(&w),
    }
}

/// Whether `text` names a time or a delay, or asks to schedule or remind. In
/// doubt it does: then a schedule goes on as asked.
fn names_a_time(text: &str) -> bool {
    // "As soon as you can" is now.
    let text = text.to_lowercase().replace("as soon as", " ");
    let w = words(&text);
    let at = |i: usize| w.get(i).map_or("", String::as_str);
    let before = |i: usize, n: usize| w[i.saturating_sub(n)..i].iter().map(String::as_str);
    w.iter().enumerate().any(|(i, word)| {
        let single = word.strip_suffix('s').unwrap_or(word);
        match word.as_str() {
            "tomorrow" | "tonight" | "noon" | "midnight" | "later" | "soon" | "shortly"
            | "daily" | "weekly" | "hourly" | "monthly" | "o'clock" | "schedule" | "scheduled"
            | "remind" | "reminder" | "alarm" | "timer" => return true,
            "am" | "pm" => return i > 0 && is_clock(at(i - 1)),
            _ => {}
        }
        if word.contains(':') || word.ends_with("am") || word.ends_with("pm") {
            return is_clock(word);
        }
        match single {
            "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday" => {
                true
            }
            "morning" | "afternoon" | "evening" | "night" => before(i, 1)
                .any(|p| matches!(p, "this" | "the" | "every" | "each" | "in" | "tomorrow")),
            // "in two minutes", "in a couple of hours", "every day", "a minute from now"
            "second" | "minute" | "min" | "moment" | "hour" | "day" | "week" | "month" | "bit"
            | "while" => {
                before(i, 4)
                    .any(|p| matches!(p, "in" | "after" | "every" | "each" | "next" | "within"))
                    && before(i, 1).any(|p| {
                        is_number(p) || matches!(p, "of" | "little" | "every" | "each" | "next")
                    })
                    || matches!(at(i + 1), "from" | "later")
            }
            _ => {
                is_clock(word)
                    && before(i, 1).any(|p| {
                        matches!(
                            p,
                            "at" | "by" | "around" | "until" | "till" | "past" | "before" | "after"
                        )
                    })
            }
        }
    })
}

#[cfg(test)]
mod tests;
