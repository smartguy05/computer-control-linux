//! What he said in a live conversation, for the steps its model calls
//! ([`Agent::perform_live`](super::Agent::perform_live)): the same notion of
//! his words as in a turn (`workers::Asked`), told from the session's events.
//!
//! A transcript can come after the call it caused. From when he begins to
//! speak until its words are here, nothing he said before counts: at worst he
//! is asked. The same once the assistant has answered.

use super::Exchange;
use super::consent::Approved;
use crate::traits::RealtimeEvent;
use crate::workers::Asked;
use std::time::Instant;

/// How many exchanges are kept (a request goes on over three questions).
const KEPT: usize = 4;

/// His words in one live conversation, and what they allowed so far.
#[derive(Debug)]
pub struct LiveWords {
    before: Vec<Exchange>,
    /// The request now going on, and since when.
    said: String,
    began: Instant,
    /// What the assistant said to it so far.
    reply: String,
    /// `said` is all of it, and it is not answered yet.
    known: bool,
    /// He began to speak and the words are not here yet.
    waiting: bool,
    /// A step was called since his words.
    acted: bool,
    /// The downloads he said yes to for this request.
    pub(super) approved: Approved,
    /// Some step of the conversation named a tool for remote access.
    pub(super) lets_in: bool,
}

impl Default for LiveWords {
    fn default() -> Self {
        Self {
            before: Vec::new(),
            said: String::new(),
            began: Instant::now(),
            reply: String::new(),
            known: false,
            waiting: false,
            acted: false,
            approved: Approved::default(),
            lets_in: false,
        }
    }
}

impl LiveWords {
    /// Follow the conversation: call it with every event of the session,
    /// before acting on it.
    pub fn follow(&mut self, event: &RealtimeEvent) {
        match event {
            RealtimeEvent::SpeechStarted => {
                self.end_the_last();
                self.waiting = true;
                self.known = false;
            }
            RealtimeEvent::UserTranscript(t) if !t.trim().is_empty() => {
                self.end_the_last();
                self.waiting = false;
                // Pieces of one sentence come without a space of their own.
                if !self.said.is_empty() && !self.said.ends_with(' ') && !t.starts_with(' ') {
                    self.said.push(' ');
                }
                self.said.push_str(t);
                self.known = true;
            }
            RealtimeEvent::AssistantTranscript(t) => self.reply.push_str(t),
            // A call's own response may end before the next call: only an
            // answer after the last call ends the request.
            RealtimeEvent::TurnComplete if !self.reply.trim().is_empty() => self.known = false,
            RealtimeEvent::ToolCall { .. } => {
                self.reply.clear();
                self.acted = true;
            }
            _ => {}
        }
    }

    /// He speaks after an answer or a step: that exchange is over (many steps
    /// end without a word). Words that were on their way still belong to when he
    /// began to speak.
    fn end_the_last(&mut self) {
        let answered = !self.reply.trim().is_empty();
        if self.waiting || !(answered || self.acted) {
            return;
        }
        self.acted = false;
        let said = vec![std::mem::take(&mut self.said)];
        let reply = std::mem::take(&mut self.reply);
        let now = Instant::now();
        self.before.push(if answered {
            Exchange::answered(said, &reply, self.began, now)
        } else {
            Exchange::closed(said, self.began, now)
        });
        if self.before.len() > KEPT {
            self.before.remove(0);
        }
        self.began = now;
        self.approved = Approved::default();
    }

    /// His words for a step called now; none when they are not known.
    pub(super) fn asked(&self) -> Asked {
        if !self.known {
            return Asked::default();
        }
        Asked::at(0, &self.said, &[], &self.before, self.began)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::risk::Consent;

    fn he(t: &str) -> RealtimeEvent {
        RealtimeEvent::UserTranscript(t.into())
    }
    fn it(t: &str) -> RealtimeEvent {
        RealtimeEvent::AssistantTranscript(t.into())
    }
    fn call() -> RealtimeEvent {
        RealtimeEvent::ToolCall {
            call_id: "1".into(),
            name: "desktop_action".into(),
            arguments: "{}".into(),
        }
    }
    use RealtimeEvent::{SpeechStarted, TurnComplete};

    fn after(events: &[RealtimeEvent]) -> Consent {
        let mut w = LiveWords::default();
        events.iter().for_each(|e| w.follow(e));
        w.asked().consent()
    }

    #[test]
    fn a_request_lasts_over_its_calls() {
        const ISO: &str = "Download the FreeBSD ISO.";
        assert_eq!(after(&[]), Consent::NONE);
        assert_eq!(after(&[SpeechStarted, he(ISO), call()]), Consent::FILE);
        let calls = [
            SpeechStarted,
            he(ISO),
            it("I'll get it."),
            call(),
            TurnComplete,
            call(),
            TurnComplete,
            call(),
        ];
        assert_eq!(after(&calls), Consent::FILE);
        // Pieces of one sentence.
        assert_eq!(after(&[he("down"), he("load it")]), Consent::NONE);
        assert_eq!(after(&[he("don't"), he("download it")]), Consent::NONE);
        assert_eq!(
            after(&[he("Please"), he(" download the ISO")]),
            Consent::FILE
        );
    }

    #[test]
    fn what_he_said_before_is_not_this_request_s() {
        let done = [
            SpeechStarted,
            he("Download the FreeBSD ISO."),
            call(),
            it("It is in Downloads."),
            TurnComplete,
        ];
        // Answered, and he said nothing since.
        assert_eq!(after(&done), Consent::NONE);
        // He speaks, and the words are not here yet when the call is.
        let speaks = [&done[..], &[SpeechStarted, call()]].concat();
        assert_eq!(after(&speaks), Consent::NONE);
        let other = [&done[..], &[he("Look up the handbook.")]].concat();
        assert_eq!(after(&other), Consent::NONE);
        // A step done without a word ends it too.
        let silent = [he("Download the ISO."), call(), TurnComplete];
        for next in [
            vec![he("Look up the handbook.")],
            vec![SpeechStarted, he("Look up the handbook.")],
            vec![SpeechStarted, call(), he("Look up the handbook.")],
        ] {
            assert_eq!(after(&[&silent[..], &next[..]].concat()), Consent::NONE);
        }
        // Late words are still his newest.
        let late = [
            &done[..],
            &[SpeechStarted, it("Sure."), he("Look up the handbook.")],
        ]
        .concat();
        assert_eq!(after(&late), Consent::NONE);
    }

    #[test]
    fn his_yes_to_an_offer_counts() {
        let offered = [
            he("Find the FreeBSD ISO."),
            it("I found it. "),
            it("Shall I download it?"),
            TurnComplete,
            SpeechStarted,
        ];
        let yes = [&offered[..], &[he("Yes.")]].concat();
        assert_eq!(after(&yes), Consent::FILE);
        let no = [&offered[..], &[he("No, just show me.")]].concat();
        assert_eq!(after(&no), Consent::NONE);
    }
}
