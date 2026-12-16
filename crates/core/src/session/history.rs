//! Earlier requests and answers, kept short so prompts stay small.

use crate::traits::{ChatTurn, Role};

/// Rolling conversation memory for one assistant.
#[derive(Debug, Clone)]
pub struct History {
    turns: Vec<ChatTurn>,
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
            max_exchanges,
        }
    }

    /// Record a finished exchange.
    pub fn push(&mut self, request: &str, answer: &str) {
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
    }

    pub fn turns(&self) -> &[ChatTurn] {
        &self.turns
    }

    pub fn clear(&mut self) {
        self.turns.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_last_exchanges() {
        let mut h = History::new(2);
        for i in 0..5 {
            h.push(&format!("q{i}"), &format!("a{i}"));
        }
        let texts: Vec<_> = h.turns().iter().map(|t| t.text.as_str()).collect();
        assert_eq!(texts, ["q3", "a3", "q4", "a4"]);
        assert_eq!(h.turns()[0].role, Role::User);
    }
}
