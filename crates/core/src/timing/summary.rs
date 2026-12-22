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
        if self.fields.is_empty() {
            return vec!["No timing lines found.".into()];
        }
        self.fields
            .iter()
            .map(|f| {
                let unit = if f.ms { " ms" } else { "" };
                let s = f.stats;
                format!(
                    "{}: median {}{unit}, worst {}{unit} ({})",
                    f.name, s.median, s.worst, s.count
                )
            })
            .collect()
    }
}

/// The fields of one log line, or `None` when it is not a timing line (any
/// other line, a timing prefix not at the start of an INFO message, or one
/// with nothing readable). Accepts the logger's own format, with or without
/// colour codes, and with a journal's prefix in front.
pub fn fields(line: &str) -> Option<Vec<(String, u64)>> {
    measured(line).map(|v| v.into_iter().map(|(n, v, _)| (n, v)).collect())
}

/// Sum up `lines` (any log; only timing lines count). Lines are read one at a
/// time and only the timing lines' numbers are kept, so a long journal piped
/// in is never held in memory.
pub fn summarize<S: AsRef<str>>(lines: impl IntoIterator<Item = S>) -> Summary {
    let mut seen: Vec<(String, bool, Vec<u64>)> = Vec::new();
    let mut read = 0;
    for line in lines {
        let Some(found) = measured(line.as_ref()) else {
            continue;
        };
        read += 1;
        for (name, value, ms) in found {
            match seen.iter_mut().find(|(n, _, _)| *n == name) {
                Some((_, _, values)) => values.push(value),
                None => seen.push((name, ms, vec![value])),
            }
        }
    }
    Summary {
        fields: seen
            .into_iter()
            .map(|(name, ms, values)| Field {
                name,
                ms,
                stats: stats(values),
            })
            .collect(),
        lines: read,
    }
}

fn stats(mut values: Vec<u64>) -> Stats {
    values.sort_unstable();
    let n = values.len();
    let median = if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2
    };
    Stats {
        count: n,
        median,
        worst: values[n - 1],
    }
}

/// Each field's name, value and whether it is in milliseconds.
fn measured(line: &str) -> Option<Vec<(String, u64, bool)>> {
    let clean = without_colour(line);
    let message = info_message(&clean)?;
    let found: Vec<(String, u64, bool)> = if let Some(rest) = message.strip_prefix(super::PREFIX) {
        parts(rest)
            .filter_map(exact)
            .filter(|(n, _, _)| n != "id")
            .collect()
    } else if let Some(rest) = step_rest(message) {
        parts(rest)
            .filter_map(exact)
            .map(|(n, v, ms)| (format!("step {n}"), v, ms))
            .collect()
    } else {
        let rest = message.strip_prefix("voice timing: ")?;
        let head = rest.split('(').next().unwrap_or_default();
        up_to_number(head)
            .map(|(n, v, ms)| (format!("voice {n}"), v, ms))
            .into_iter()
            .collect()
    };
    (!found.is_empty()).then_some(found)
}

/// The message of an INFO line in `tracing_subscriber`'s format, after any
/// journal prefix.
fn info_message(line: &str) -> Option<&str> {
    let levels = ["TRACE", "DEBUG", "INFO", "WARN", "ERROR"];
    let mut offset = 0;
    for word in line.split_whitespace() {
        let at = offset + line[offset..].find(word)?;
        offset = at + word.len();
        if !levels.contains(&word) {
            continue;
        }
        if word != "INFO" {
            return None;
        }
        let (target, message) = line[offset..].split_once(": ")?;
        let target = target.trim();
        if target.is_empty() || target.contains(char::is_whitespace) {
            return None;
        }
        return Some(message.trim_start());
    }
    None
}

/// What follows `step N timing: `.
fn step_rest(message: &str) -> Option<&str> {
    let r = message.strip_prefix("step ")?;
    let (n, rest) = r.split_once(' ')?;
    if n.is_empty() || !n.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    rest.strip_prefix("timing: ")
}

fn parts(rest: &str) -> impl Iterator<Item = &str> {
    rest.split([',', '(', ')'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
}

fn plain(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_lowercase())
        && word.chars().all(|c| c.is_ascii_lowercase() || c == '-')
}

/// `label number [ms]`, nothing else.
fn exact(part: &str) -> Option<(String, u64, bool)> {
    let words: Vec<&str> = part.split_whitespace().collect();
    let (ms, words) = match words.split_last()? {
        (&"ms", rest) => (true, rest),
        _ => (false, &words[..]),
    };
    let (number, label) = words.split_last()?;
    let value = number.parse().ok()?;
    (!label.is_empty() && label.iter().all(|w| plain(w))).then(|| (label.join(" "), value, ms))
}

/// Plain label words up to the first number (and its `ms`); the rest is dropped.
fn up_to_number(text: &str) -> Option<(String, u64, bool)> {
    let mut label = Vec::new();
    let mut words = text.split_whitespace();
    while let Some(word) = words.next() {
        if let Ok(value) = word.parse() {
            if label.is_empty() {
                return None;
            }
            return Some((label.join(" "), value, words.next() == Some("ms")));
        }
        if !plain(word) {
            return None;
        }
        label.push(word);
    }
    None
}

/// `line` without ANSI colour codes (`ESC [ … letter`).
fn without_colour(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        for c in chars.by_ref() {
            if c.is_ascii_alphabetic() {
                break;
            }
        }
    }
    out
}
