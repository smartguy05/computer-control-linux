//! Earlier requests and answers, kept short so prompts stay small.

use super::Exchange;
use crate::traits::{ChatTurn, Role};

/// Rolling conversation memory for one assistant.
#[derive(Debug, Clone)]
pub struct History {
    turns: Vec<ChatTurn>,
    /// How each request/answer pair of `turns` ended.
    exchanges: Vec<Exchange>,
    max_exchanges: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::new(8)
    }
}

impl History {
    /// Keep at most `max_exchanges` request/answer pairs.
    pub fn new(max_exchanges: usize) -> Self {
        Self {
            turns: Vec::new(),
            exchanges: Vec::new(),
            max_exchanges,
        }
    }

    /// Record an exchange: `request` and `answer` are what the model reads of
    /// it, `exchange` how it really went.
    pub fn push(&mut self, request: &str, answer: &str, exchange: Exchange) {
        self.exchanges.push(exchange);
        self.turns.push(ChatTurn {
            role: Role::User,
            text: request.to_string(),
        });
        self.turns.push(ChatTurn {
            role: Role::Assistant,
            text: answer.to_string(),
        });
        let excess = self.turns.len().saturating_sub(self.max_exchanges * 2);
        self.turns.drain(..excess);
        self.exchanges.drain(..excess / 2);
    }

    pub fn turns(&self) -> &[ChatTurn] {
        &self.turns
    }

    /// The same exchanges, oldest first, as they went.
    pub fn exchanges(&self) -> &[Exchange] {
        &self.exchanges
    }

    /// Whether the last exchange ended by asking him something.
    pub(crate) fn ends_with_question(&self) -> bool {
        self.exchanges.last().is_some_and(|e| e.question.is_some())
    }

    pub fn clear(&mut self) {
        self.turns.clear();
        self.exchanges.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_last_exchanges() {
        let mut h = History::new(2);
        let now = std::time::Instant::now();
        for i in 0..5 {
            let (q, a) = (format!("q{i}"), format!("a{i}"));
            h.push(&q, &a, Exchange::answered(vec![q.clone()], &a, now, now));
        }
        let texts: Vec<_> = h.turns().iter().map(|t| t.text.as_str()).collect();
        assert_eq!(texts, ["q3", "a3", "q4", "a4"]);
        assert_eq!(h.turns()[0].role, Role::User);
        let said: Vec<_> = h.exchanges().iter().map(|e| e.said[0].as_str()).collect();
        assert_eq!(said, ["q3", "q4"], "in step with the turns");
        h.clear();
        assert!(h.turns().is_empty() && h.exchanges().is_empty());
    }
}
