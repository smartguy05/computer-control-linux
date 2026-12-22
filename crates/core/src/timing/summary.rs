//! The `timings` command's reader: median, worst and count per field over a
//! log's timing lines. It reads ONLY INFO lines whose message starts with a
//! timing prefix (`turn timing: `, `step N timing: `, `voice timing: `), and only
//! their `label number [ms]` parts with plain labels, so nothing else in a log
//! (his words, a reply, a window title) can reach its output.
//!
//! Field names: a turn line's labels as they are (`stt openai`, `first audio`,
//! `steps`); a step line's with `step ` in front (`step model`, `step total`); a
//! voice line's with `voice ` in front, cut at its number (`voice wake word
//! check`, `voice first audio`). The turn id (`id`) is not a field.

/// Median, worst and count of one field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub count: usize,
    /// The middle value; with an even count, the mean of the two middle ones
    /// (rounded down).
    pub median: u64,
    /// The largest value.
    pub worst: u64,
}

/// One field's name and numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    /// Milliseconds, or a count for `steps`.
    pub ms: bool,
    pub stats: Stats,
}

/// Every field seen, in the order first seen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub fields: Vec<Field>,
    /// Timing lines read.
    pub lines: usize,
}

impl Summary {
    /// One field by name.
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// What `timings` prints: one line per field, `first audio: median 900 ms,
    /// worst 2100 ms (12)` (`steps: median 2, worst 5 (12)`), or one line saying
    /// no timing lines were found.
    pub fn report(&self) -> Vec<String> {
        todo!("timings report")
    }
}

/// The fields of one log line, or `None` when it is not a timing line (any
/// other line, a timing prefix not at the start of an INFO message, or one
/// with nothing readable). Accepts the logger's own format, with or without
/// colour codes, and with a journal's prefix in front.
pub fn fields(line: &str) -> Option<Vec<(String, u64)>> {
    let _ = line;
    todo!("timing fields of one line")
}

/// Sum up `lines` (any log; only timing lines count).
pub fn summarize<'a>(lines: impl IntoIterator<Item = &'a str>) -> Summary {
    let _ = lines.into_iter();
    todo!("summarize timing lines")
}
