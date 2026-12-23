//! What is never read out: links, paths and long codes.

/// A token nobody can listen to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Odd {
    Link,
    Path,
    Code,
}

impl Odd {
    fn noun(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Path => "file",
            Self::Code => "code",
        }
    }
}

/// Longest run of letters, digits and joiners with a digit in it that is
/// still a word ("x86_64", "Fedora-41"); a longer one is a code or a file.
const LONGEST_NAME: usize = 24;
/// A hexadecimal run this long is a checksum or an id.
const HEX: usize = 12;

/// The token without the punctuation around it.
fn core(word: &str) -> &str {
    word.trim_start_matches(['"', '\'', '(', '[', '<', '“', '‘', '`'])
        .trim_end_matches([
            '"', '\'', ')', ']', '>', '”', '’', '`', ',', ';', ':', '!', '?', '.',
        ])
}

/// "example.com/x": a host, then a path.
fn host_and_path(w: &str) -> bool {
    let Some((host, _)) = w.split_once('/') else {
        return false;
    };
    host.rsplit_once('.').is_some_and(|(name, tld)| {
        !name.is_empty() && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic())
    })
}

fn is_path(w: &str) -> bool {
    let b = w.as_bytes();
    let rooted = ["/", "~/", "./", "../", "\\\\"]
        .iter()
        .any(|p| w.strip_prefix(p).is_some_and(|r| !r.is_empty()));
    let drive =
        b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    // "and/or" and "12/22/2026" are words; "a/b/c" is a path.
    let deep = w.matches(['/', '\\']).count() >= 2 && w.chars().any(char::is_alphabetic);
    rooted || drive || deep
}

pub(super) fn kind(word: &str) -> Option<Odd> {
    let w = core(word);
    if w.contains("://") || w.to_ascii_lowercase().starts_with("www.") || host_and_path(w) {
        return Some(Odd::Link);
    }
    if is_path(w) {
        return Some(Odd::Path);
    }
    let digit = w.chars().any(|c| c.is_ascii_digit());
    let hex = w.len() >= HEX && w.chars().all(|c| c.is_ascii_hexdigit());
    // A long number is a number (a phone's, a price's): hexadecimal needs a letter.
    if hex && digit && w.chars().any(|c| c.is_ascii_alphabetic()) {
        return Some(Odd::Code);
    }
    (w.chars().count() > LONGEST_NAME && digit).then(|| {
        let file = w.rsplit_once('.').is_some_and(|(_, ext)| {
            (1..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric())
        });
        if file { Odd::Path } else { Odd::Code }
    })
}

/// `text` with every link, path and long code said by its kind ("I saved it
/// to a file."), its line breaks kept.
pub fn speakable(text: &str) -> String {
    const DETERMINERS: [&str; 8] = ["a", "an", "the", "your", "my", "this", "that", "its"];
    let line = |line: &str| {
        let mut out: Vec<String> = Vec::new();
        for word in line.split_whitespace() {
            let Some(odd) = kind(word) else {
                out.push(word.to_string());
                continue;
            };
            let inner = core(word);
            let at = word.find(inner).unwrap_or(0);
            let (before, after) = (&word[..at], &word[at + inner.len()..]);
            let bare = out
                .last()
                .is_some_and(|w| DETERMINERS.contains(&w.to_lowercase().as_str()));
            let article = if bare { "" } else { "a " };
            out.push(format!("{before}{article}{}{after}", odd.noun()));
        }
        out.join(" ")
    };
    text.lines().map(line).collect::<Vec<_>>().join("\n")
}
