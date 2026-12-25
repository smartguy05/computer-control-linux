//! Bounded content: long text shortened in the middle with its length said,
//! multi-line text as its first line and its line count.

/// How far a cut may move back (or forward) to fall between words.
const WORD_SLACK: usize = 15;

/// `text` within `max` characters: when longer, its start and its end with
/// "…" between them and its length said ("(1000 characters)"), all within
/// `max` (a `max` too small for the length's words goes over it).
pub fn shorten(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    if n <= max {
        return text.to_string();
    }
    let said = format!(" ({n} characters)");
    let max = max.saturating_sub(said.chars().count()).max(3);
    let head_len = max * 2 / 3;
    let tail_len = max - head_len - 1;
    let head = cut_back(&chars[..head_len]);
    let tail = cut_forward(&chars[n - tail_len..]);
    format!("{}…{}{said}", head.trim_end(), tail.trim_start())
}

/// Multi-line `text` as its first line and its line count ("Dear Sam, … (3
/// lines)"), within `max` characters; one line is [`shorten`]ed.
pub fn summarise(text: &str, max: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    match lines.as_slice() {
        [] => String::new(),
        [one] => shorten(one.trim(), max),
        [first, ..] => {
            let said = format!(" … ({} lines)", lines.len());
            let room = max.saturating_sub(said.chars().count()).max(3);
            format!("{}{said}", shorten(first.trim(), room))
        }
    }
}

/// Whether `text` has more than one non-blank line.
pub(super) fn multi_line(text: &str) -> bool {
    text.lines().filter(|l| !l.trim().is_empty()).count() > 1
}

/// The non-blank lines of `text` joined with `sep` (for speech).
pub(super) fn joined(text: &str, sep: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(sep)
}

/// `head` ended at its last whitespace, when that is near its end.
fn cut_back(head: &[char]) -> String {
    let at = head
        .iter()
        .rposition(|c| c.is_whitespace())
        .filter(|&i| head.len() - i <= WORD_SLACK && i > 0);
    head[..at.unwrap_or(head.len())].iter().collect()
}

/// `tail` started after its first whitespace, when that is near its start.
fn cut_forward(tail: &[char]) -> String {
    let at = tail
        .iter()
        .position(|c| c.is_whitespace())
        .filter(|&i| i <= WORD_SLACK && i + 1 < tail.len());
    tail[at.map_or(0, |i| i + 1)..].iter().collect()
}
