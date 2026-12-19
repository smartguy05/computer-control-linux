//! Read a `done` message out of a reply that is still arriving.
//!
//! The model writes one JSON action, a few tokens at a time. Once it is clear the
//! action is `done`, the words of its `"message"` can be spoken and shown before
//! the closing brace arrives. [`DoneMessage`] watches the partial text and hands
//! out the message as it grows, decoded (escapes included). Nothing comes out for
//! any other action, nor before `"action":"done"` has been seen: a message written
//! first is held until then.
//!
//! Only the first top-level object counts, as in [`super::extract_json_object`];
//! anything before its `{` (a code fence, a sentence) is skipped.

/// What the reader expects next inside the top-level object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expect {
    Key,
    Colon,
    Value,
    Comma,
}

/// Which string is being read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Key,
    Action,
    Message,
    Skip,
}

/// Incremental reader for the `"message"` of a `done` action. See the module docs.
#[derive(Debug, Default)]
pub struct DoneMessage {
    /// Nesting depth; 0 before the first `{` and after the object closed.
    depth: usize,
    started: bool,
    closed: bool,
    expect: Option<Expect>,
    /// Inside a string, and which one.
    string: Option<Target>,
    /// After a backslash inside a string.
    backslash: bool,
    /// Hex digits of a `\u` escape read so far.
    unicode: Option<String>,
    /// A high surrogate waiting for its low half.
    high: Option<u16>,
    key: String,
    /// The key whose value comes next.
    current: String,
    action: String,
    /// `Some` once the action string is complete.
    action_known: Option<bool>,
    /// Whether a message string has been seen (only the first one counts).
    message_seen: bool,
    message: String,
    /// How much of `message` has been handed out.
    given: usize,
}

impl DoneMessage {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed the next piece of the reply; returns the message text that became
    /// available (empty when there is none yet, or it is not a `done`).
    pub fn push(&mut self, chunk: &str) -> String {
        for c in chunk.chars() {
            if self.closed {
                break;
            }
            self.step(c);
        }
        self.release()
    }

    /// The whole message handed out so far.
    pub fn given(&self) -> &str {
        &self.message[..self.given]
    }

    /// Whether the action is known to be `done`.
    pub fn is_done(&self) -> bool {
        self.action_known == Some(true)
    }

    fn release(&mut self) -> String {
        if !self.is_done() || self.given == self.message.len() {
            return String::new();
        }
        let out = self.message[self.given..].to_string();
        self.given = self.message.len();
        out
    }

    fn step(&mut self, c: char) {
        if let Some(target) = self.string {
            self.in_string(target, c);
            return;
        }
        if !self.started {
            if c == '{' {
                self.started = true;
                self.depth = 1;
                self.expect = Some(Expect::Key);
            }
            return;
        }
        match c {
            '"' => {
                let target = if self.depth > 1 {
                    Target::Skip
                } else {
                    match self.expect {
                        Some(Expect::Key) => {
                            self.key.clear();
                            Target::Key
                        }
                        Some(Expect::Value) => match self.current.as_str() {
                            "action" => Target::Action,
                            "message" if !self.message_seen => {
                                self.message_seen = true;
                                Target::Message
                            }
                            _ => Target::Skip,
                        },
                        _ => Target::Skip,
                    }
                };
                self.string = Some(target);
            }
            '{' | '[' => {
                if self.depth == 1 {
                    self.expect = Some(Expect::Comma);
                }
                self.depth += 1;
            }
            '}' | ']' => {
                self.depth = self.depth.saturating_sub(1);
                if self.depth == 0 {
                    self.closed = true;
                }
            }
            ':' if self.depth == 1 => self.expect = Some(Expect::Value),
            ',' if self.depth == 1 => self.expect = Some(Expect::Key),
            // A bare value (number, true, null) at the top level.
            c if self.depth == 1 && !c.is_whitespace() && self.expect == Some(Expect::Value) => {
                self.expect = Some(Expect::Comma);
            }
            _ => {}
        }
    }

    fn in_string(&mut self, target: Target, c: char) {
        if let Some(hex) = &mut self.unicode {
            hex.push(c);
            if hex.len() == 4 {
                let code = u16::from_str_radix(hex, 16).unwrap_or(0xFFFD);
                self.unicode = None;
                self.unit(target, code);
            }
            return;
        }
        if self.backslash {
            self.backslash = false;
            let decoded = match c {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'b' => '\u{8}',
                'f' => '\u{c}',
                'u' => {
                    self.unicode = Some(String::new());
                    return;
                }
                other => other,
            };
            self.text(target, decoded);
            return;
        }
        match c {
            '\\' => self.backslash = true,
            '"' => self.end_string(target),
            c => self.text(target, c),
        }
    }

    /// One UTF-16 unit from a `\u` escape.
    fn unit(&mut self, target: Target, code: u16) {
        if (0xD800..0xDC00).contains(&code) {
            self.high = Some(code);
            return;
        }
        let c = match self.high.take() {
            Some(high) if (0xDC00..0xE000).contains(&code) => {
                let full =
                    0x10000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(code) - 0xDC00);
                char::from_u32(full)
            }
            _ => char::from_u32(u32::from(code)),
        };
        self.text(target, c.unwrap_or('\u{FFFD}'));
    }

    fn text(&mut self, target: Target, c: char) {
        match target {
            Target::Key => self.key.push(c),
            Target::Action => self.action.push(c),
            Target::Message => self.message.push(c),
            Target::Skip => {}
        }
    }

    fn end_string(&mut self, target: Target) {
        self.string = None;
        self.high = None;
        if self.depth > 1 {
            return;
        }
        match target {
            Target::Key => {
                self.current = std::mem::take(&mut self.key);
                self.expect = Some(Expect::Colon);
            }
            Target::Action => {
                self.action_known = Some(self.action.trim().eq_ignore_ascii_case("done"));
                self.expect = Some(Expect::Comma);
            }
            Target::Message | Target::Skip => self.expect = Some(Expect::Comma),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feed `text` in pieces of `size` characters and collect what comes out.
    fn feed(text: &str, size: usize) -> (Vec<String>, String) {
        let mut reader = DoneMessage::new();
        let chars: Vec<char> = text.chars().collect();
        let mut parts = Vec::new();
        for piece in chars.chunks(size) {
            let out = reader.push(&piece.iter().collect::<String>());
            if !out.is_empty() {
                parts.push(out);
            }
        }
        let given = reader.given().to_string();
        (parts, given)
    }

    #[test]
    fn streams_a_done_message_as_it_arrives() {
        let (parts, given) = feed(r#"{"action":"done","message":"It is sunny. Enjoy!"}"#, 4);
        assert!(parts.len() > 2, "{parts:?}");
        assert_eq!(given, "It is sunny. Enjoy!");
    }

    #[test]
    fn holds_a_message_written_before_the_action() {
        let mut reader = DoneMessage::new();
        assert_eq!(reader.push(r#"{"message":"Hi there","#), "");
        assert_eq!(reader.push(r#" "action": "done"}"#), "Hi there");
    }

    #[test]
    fn says_nothing_for_other_actions() {
        for text in [
            r#"{"action":"click","x":0.5,"y":0.5,"message":"Click Send"}"#,
            r#"{"message":"Looking","action":"point","x":0.1,"y":0.2}"#,
            r#"{"action":"tool","name":"web_search","args":{"message":"x","action":"done"}}"#,
        ] {
            assert_eq!(feed(text, 3).1, "", "{text}");
        }
    }

    #[test]
    fn decodes_escapes_split_across_pieces() {
        let text =
            r#"{"action":"done","message":"Line one\nSaid \"hi\" \u00e9 \ud83d\ude00 \\ end"}"#;
        for size in 1..8 {
            assert_eq!(feed(text, size).1, "Line one\nSaid \"hi\" é 😀 \\ end");
        }
    }

    #[test]
    fn skips_a_fence_and_text_after_the_object() {
        let text =
            "```json\n{\"action\": \"done\", \"message\": \"Yes.\"}\n```\n{\"message\":\"no\"}";
        assert_eq!(feed(text, 5).1, "Yes.");
    }

    #[test]
    fn ignores_keys_inside_nested_values_and_bare_values() {
        let text = r#"{"review": true, "shapes": [{"action":"x","message":"no"}], "action":"done", "n": 3, "message":"ok"}"#;
        assert_eq!(feed(text, 2).1, "ok");
    }

    #[test]
    fn plain_text_replies_give_nothing() {
        assert_eq!(feed("It is sunny today.", 3).1, "");
    }

    #[test]
    fn keeps_unicode_text_whole() {
        assert_eq!(
            feed(r#"{"action":"done","message":"Ça coûte 5 €"}"#, 1).1,
            "Ça coûte 5 €"
        );
    }
}
