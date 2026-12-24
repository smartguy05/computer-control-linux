//! One earlier request in the history and how it ended, recorded as it
//! happened: what his next words may continue (`workers::Asked`) is never
//! guessed from the text kept for the model.

use crate::action::risk::Consent;
use crate::spoken::sentences;
use std::time::Instant;

/// A question of ours that ended an exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Question {
    pub text: String,
    /// The reply ended with it. Else it opened the reply and an explanation
    /// followed ("Do you mean FreeBSD? It is …").
    pub last: bool,
}

impl Question {
    /// The question `reply` asks him: its last sentence, else its first. One
    /// in the middle is part of an answer ("The article asks: …?").
    fn of(reply: &str) -> Option<Self> {
        let all = sentences(reply);
        let asks = |s: &&str| {
            s.trim_end_matches(['"', '”', '\'', '’', ')'])
                .ends_with('?')
        };
        let found = |s: &str, last| Self {
            text: s.to_string(),
            last,
        };
        all.last()
            .filter(|s| asks(s))
            .map(|s| found(s, true))
            .or_else(|| all.first().filter(|s| asks(s)).map(|s| found(s, false)))
    }
}

/// His request as it goes from one assistant to another: its text may quote a
/// question of ours, so what he allowed goes beside it and is never read out
/// of the text again.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Carried {
    pub text: String,
    pub consent: Consent,
}

/// An earlier request, with what must not be read out of its text.
#[derive(Debug, Clone, PartialEq)]
pub struct Exchange {
    /// His own words, oldest first: the request and what he said while it ran.
    pub(crate) said: Vec<String>,
    /// What we asked him at its end: only when it finished with an answer of
    /// ours, never when it was stopped or failed.
    pub(crate) question: Option<Question>,
    /// It finished with an answer of ours: he may go on from it.
    pub(crate) finished: bool,
    /// It ran in the background because he had asked for that.
    pub(crate) background: bool,
    /// What that task was allowed: his answer goes on with it.
    pub(crate) consent: Consent,
    /// The task it goes on with, which began in an earlier turn.
    pub(crate) task: Option<Carried>,
    pub(crate) began: Instant,
    pub(crate) ended: Instant,
}

impl Exchange {
    /// A request that finished with `reply`.
    pub fn answered(said: Vec<String>, reply: &str, began: Instant, ended: Instant) -> Self {
        Self {
            question: Question::of(reply),
            finished: true,
            ..Self::closed(said, began, ended)
        }
    }

    /// A request nothing goes on from: stopped, failed, or answered by the app.
    pub fn closed(said: Vec<String>, began: Instant, ended: Instant) -> Self {
        Self {
            said,
            question: None,
            finished: false,
            background: false,
            consent: Consent::default(),
            task: None,
            began,
            ended,
        }
    }

    /// A background task that ended at `ended` by asking him `question`. Its
    /// request may be the model's words, so none of it counts as his; what he
    /// allowed it comes as `consent`.
    pub(crate) fn from_background(question: &str, consent: Consent, ended: Instant) -> Self {
        Self {
            background: true,
            consent,
            ..Self::answered(Vec::new(), question, ended, ended)
        }
    }

    /// A task the assistant chose the background for that ended at `ended` by
    /// asking him `question`. It runs on his own request, and he never asked
    /// for the background.
    pub(crate) fn from_chosen(task: Carried, question: &str, ended: Instant) -> Self {
        Self {
            task: Some(task),
            ..Self::answered(Vec::new(), question, ended, ended)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_reply_s_last_or_first_sentence_is_a_question_to_him() {
        let of = |t| Question::of(t).map(|q| (q.text, q.last));
        assert_eq!(
            of("There are two. Do you mean FreeBSD?"),
            Some(("Do you mean FreeBSD?".into(), true))
        );
        assert_eq!(
            of("Do you mean FreeBSD? It is free."),
            Some(("Do you mean FreeBSD?".into(), false))
        );
        assert_eq!(
            of("It asks: \"why?\""),
            Some(("It asks: \"why?\"".into(), true))
        );
        assert_eq!(of("I read it. Do apps run at night? It says yes."), None);
        assert_eq!(of("Done, see https://a.example/s?q=bsd"), None);
        assert_eq!(of(""), None);
    }

    #[test]
    fn a_closed_exchange_asks_nothing() {
        let now = Instant::now();
        let e = Exchange::closed(vec!["find it?".into()], now, now);
        assert!(e.question.is_none() && !e.background);
    }
}
