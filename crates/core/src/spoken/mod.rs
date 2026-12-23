//! How long a line the app says may be, and what is never read out (B3, the
//! owner: "it read all that"). Everything said to confirm something that was
//! set up or done is ONE short plain sentence of at most [`MAX_WORDS`] words
//! that names the thing by a short [`title`]: never a task's whole text, a
//! link, a path, a checksum or a list. The full text goes on the card, the
//! panel and into the history (so "what is it" can be answered).
//!
//! Three shapes, all pure:
//! - [`naming`]: a confirmation around a name ("Okay, I'll" + "download
//!   FreeBSD" + "today at 7 PM"). Only the name is ever cut: the time is what
//!   he must hear right.
//! - [`brief`]: the first sentence of a text someone else wrote, bounded.
//! - [`announcement`]: a line said before some work, whole sentences while
//!   they fit.

mod odd;

pub use odd::speakable;

/// Most words of a spoken confirmation.
pub const MAX_WORDS: usize = 15;
/// Most words of a thing's name inside one.
pub const TITLE_WORDS: usize = 8;
/// Most words of a line said before some work.
pub const ANNOUNCE_WORDS: usize = 20;
/// A name shorter than this says nothing ("find the").
const MIN_NAME: usize = 2;

/// Words that cannot end a line that was cut ("the ISO from the").
const DANGLING: [&str; 40] = [
    "a", "an", "the", "of", "to", "from", "in", "into", "on", "onto", "at", "by", "for", "with",
    "and", "or", "but", "then", "that", "which", "who", "its", "it's", "his", "her", "my", "your",
    "our", "their", "this", "these", "as", "is", "are", "was", "using", "via", "if", "when",
    "because",
];

/// Whether `word`'s full stop is an abbreviation's ("Dr. Smith", "3 p.m."),
/// not a sentence's end.
fn abbreviates(word: &str) -> bool {
    const SHORT: [&str; 12] = [
        "dr", "mr", "mrs", "ms", "st", "jr", "sr", "prof", "vs", "a.m", "p.m", "e.g",
    ];
    word.strip_suffix('.')
        .is_some_and(|w| SHORT.contains(&w.to_lowercase().as_str()))
}

fn count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// `words` without the ones that cannot end a line, and without a trailing
/// comma or the like.
fn finish_cut(words: &[&str]) -> String {
    let bare = |w: &str| {
        w.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let mut n = words.len();
    while n > 0
        && (bare(words[n - 1]).is_empty() || DANGLING.contains(&bare(words[n - 1]).as_str()))
    {
        n -= 1;
    }
    words[..n]
        .join(" ")
        .trim_end_matches([',', ';', ':', '-', '–', '—', '.', '!', '?'])
        .to_string()
}

/// A short name for the thing `text` describes: its first clause, up to
/// `max` words, ending before anything that cannot be said (a link, a path, a
/// checksum) and never on a dangling word. Empty when nothing is left.
pub fn title(text: &str, max: usize) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let mut words: Vec<&str> = Vec::new();
    for word in line.split_whitespace() {
        if words.len() == max || odd::kind(word).is_some() || word.starts_with(['(', '[', '{']) {
            break;
        }
        let word = word.trim_start_matches(['"', '“', '\'', '‘', '*', '#', '-']);
        if word.is_empty() || (words.is_empty() && word.eq_ignore_ascii_case("please")) {
            continue;
        }
        let clean = word.trim_end_matches(['"', '”', '\'', '’', '*', ')']);
        words.push(clean);
        let ends = (clean.ends_with(['.', ';', ':', '!', '?']) && !abbreviates(clean))
            || (clean.ends_with(',') && words.len() > MIN_NAME);
        if ends {
            break;
        }
    }
    finish_cut(&words)
}

/// `name` as it follows "I'll": a sentence's capital goes ("Summarize the
/// news"), a name's stays ("FreeBSD", "NASA").
pub fn lower_first(name: &str) -> String {
    let first = name.split_whitespace().next().unwrap_or("");
    let mut chars = first.chars();
    let sentence_case = chars.next().is_some_and(char::is_uppercase)
        && first.chars().count() > 1
        && chars.all(|c| c.is_lowercase() || c == '-');
    if !sentence_case {
        return name.to_string();
    }
    let mut all = name.chars();
    all.next()
        .into_iter()
        .flat_map(char::to_lowercase)
        .chain(all)
        .collect()
}

/// "`before` `name` `after`." within [`MAX_WORDS`]: the name is shortened to
/// fit, `before` and `after` never are. `None` when no name worth saying
/// fits: say it without one.
pub fn naming(before: &str, name: &str, after: &str) -> Option<String> {
    let room = MAX_WORDS.checked_sub(count(before) + count(after))?;
    let short = title(name, room.min(TITLE_WORDS));
    let whole = count(name) <= count(&short);
    if short.is_empty() || (count(&short) < MIN_NAME && !whole) {
        return None;
    }
    let line = [before.trim(), &short, after.trim()]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    Some(format!("{line}."))
}

/// The first sentence of `text`: up to a `.`, `!` or `?` followed by a space
/// or the end, or a line's end. A number's point ("$212.50", "41.1") or a
/// file name ("fedora.iso") never ends it. `None` when there is nothing.
pub fn first_sentence(text: &str) -> Option<&str> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let mut chars = line.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let ends =
            matches!(c, '.' | '!' | '?') && chars.peek().is_none_or(|(_, n)| n.is_whitespace());
        let end = at + c.len_utf8();
        let last = chars.peek().is_none();
        let word = line[..end].rsplit(char::is_whitespace).next().unwrap_or("");
        if ends && (last || !abbreviates(word)) {
            return Some(&line[..end]);
        }
    }
    Some(line)
}

/// The first sentence of `text` that asks something.
pub fn question(text: &str) -> Option<&str> {
    let mut rest = text.trim();
    loop {
        let sentence = first_sentence(rest)?;
        if sentence.ends_with('?') {
            return Some(sentence);
        }
        rest = rest.trim_start()[sentence.len()..].trim_start();
    }
}

/// One sentence cut to `max` words: at its last comma when that keeps at
/// least half, else at the word.
fn cut(sentence: &str, max: usize) -> String {
    let words: Vec<&str> = sentence.split_whitespace().collect();
    if words.len() <= max {
        let mut out = words.join(" ");
        if !out.is_empty() && !out.ends_with(['.', '!', '?', '…']) {
            out.push('.');
        }
        return out;
    }
    let kept = &words[..max];
    let comma = kept
        .iter()
        .rposition(|w| w.ends_with([',', ';', ':']))
        .map(|i| i + 1)
        .filter(|n| *n * 2 >= max)
        .unwrap_or(max);
    format!("{}.", finish_cut(&kept[..comma]))
}

/// The first sentence of `text`, sayable ([`speakable`]) and at most `max`
/// words. Empty when `text` is.
pub fn brief(text: &str, max: usize) -> String {
    let text = speakable(text);
    first_sentence(&text).map_or_else(String::new, |s| cut(s, max))
}

/// A line said before some work: sayable, whole sentences while they fit in
/// [`ANNOUNCE_WORDS`]; a first one too long by itself is cut.
pub fn announcement(text: &str) -> String {
    let text = speakable(text);
    let mut rest = text.as_str();
    let mut out = String::new();
    while let Some(sentence) = first_sentence(rest) {
        if out.is_empty() {
            out = cut(sentence, ANNOUNCE_WORDS);
        } else if count(&out) + count(sentence) <= ANNOUNCE_WORDS {
            out.push(' ');
            out.push_str(sentence);
        } else {
            break;
        }
        rest = rest.trim_start()[sentence.len()..].trim_start();
    }
    out
}

#[cfg(test)]
mod tests;
