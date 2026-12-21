//! File paths and web addresses out of problem reports. A path names the user
//! (`/home/harold`, `C:\Users\Harold`) and private files ("Last Will - Harold
//! Smith.pdf"); a web address's path and query can carry tokens and private
//! ids. So:
//!
//! - a path keeps only where it starts (`~` for a home folder, else `/` or
//!   `\`, the drive or `\\`; nothing for one that starts at a folder or an
//!   environment variable) and its file's extension: `~/…/*.pdf`,
//!   `C:\…\*.docx`, `…/*.pdf`. Verbatim (`\\?\C:\…`), rooted (`\Users\…`),
//!   variable (`%USERPROFILE%\…`, `$HOME/…`) and relative (`Documents/…`)
//!   shapes count;
//! - a web address keeps its scheme and host, with a scheme or without
//!   (`www.bank.example/…`; `addresses.rs`);
//! - an `open` step's target that is neither keeps at most its extension
//!   (`*.pdf`), or becomes [`A_FILE`].
//!
//! Text is never parsed for meaning: anything that looks like a path is cut,
//! and where a path ends is guessed generously (file names have spaces), so a
//! report may lose a few words after a path but never keeps a file's name.

use super::addresses::{opaque_scheme, url_at};

/// What an `open` target with nothing worth keeping becomes.
pub(super) const A_FILE: &str = "[a file]";

/// Characters after which a path or web address may start.
const BEFORE: &[char] = &['(', '[', '{', '"', '\'', '`', '<', '=', ',', ';', ':'];

/// Characters that end a path (none of them is allowed in a Windows file
/// name; `*` is, in what this module writes).
const PATH_END: &[char] = &['"', '`', '\n', '\r', '<', '>', '|', '?'];

/// Folders a relative path may start at ("Documents/…").
const FOLDERS: &[&str] = &[
    "documents",
    "desktop",
    "downloads",
    "pictures",
    "music",
    "videos",
    "appdata",
    "onedrive",
    "dropbox",
    "library",
    "users",
    "home",
];

/// Environment variables that name the home folder.
const HOME_VARS: &[&str] = &["userprofile", "home", "homepath"];

/// `text` with every path and web address cut down (see the module docs).
pub(super) fn without_paths(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let starts_here = i == 0 || chars[i - 1].is_whitespace() || BEFORE.contains(&chars[i - 1]);
        if starts_here {
            if let Some((len, short)) = url_at(&chars[i..]) {
                out.push_str(&short);
                i += len;
                continue;
            }
            if let Some(root) = root_at(&chars[i..]).or_else(|| relative_at(&chars[i..])) {
                let opened_by = (i > 0).then(|| chars[i - 1]);
                let skip = verbatim_len(&chars[i..]);
                let len = skip + path_len(&chars[i + skip..], opened_by);
                let span: String = chars[i..i + len].iter().collect();
                out.push_str(&shorten(&span, root));
                i += len + query_len(&chars[i + len..]);
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// An `open` step's target, as a report shows it.
pub(super) fn open_target(target: &str) -> String {
    let t = target.trim();
    let chars: Vec<char> = t.chars().collect();
    // An address has nothing worth keeping after its host (a query may
    // even hold spaces).
    if let Some((_, short)) = url_at(&chars) {
        return short;
    }
    if root_at(&chars).is_some() {
        return without_paths(t);
    }
    if let Some(scheme) = opaque_scheme(t) {
        return format!("{scheme}:…");
    }
    match extension(t) {
        Some(ext) => format!("*.{ext}"),
        None => A_FILE.to_string(),
    }
}

/// Where a path starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Root {
    /// A home folder (`~`, `/home/<name>`, `/Users/<name>`, `C:\Users\<name>`,
    /// `%USERPROFILE%`, `$HOME`).
    Home,
    /// `/` or `\` (not a home folder).
    Slash,
    /// A folder or another environment variable: nothing of it is kept.
    Relative,
    /// `\\server`.
    Unc,
    /// A drive letter.
    Drive(char),
}

/// The root of a path at the start of `chars`, if one starts there.
pub(super) fn root_at(chars: &[char]) -> Option<Root> {
    let at = |n: usize| chars.get(n).copied();
    let sep = |c: Option<char>| matches!(c, Some('/' | '\\'));
    let name = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || "._~-$".contains(c));
    // `\\?\` and `\\.\` (verbatim and device paths): the root of what follows.
    let skip = verbatim_len(chars);
    if skip > 0 {
        let rest: String = chars[skip..].iter().take(4).collect();
        if rest.to_ascii_lowercase().starts_with("unc\\") {
            return Some(Root::Unc);
        }
        return root_at(&chars[skip..]).or(Some(Root::Unc));
    }
    if let Some((var, len)) = variable_at(chars)
        && sep(at(len))
    {
        let home = HOME_VARS.contains(&var.to_ascii_lowercase().as_str());
        return Some(if home { Root::Home } else { Root::Relative });
    }
    match (at(0), at(1), at(2)) {
        (Some('~'), None, _) => Some(Root::Home),
        (Some('~'), c, _) if sep(c) => Some(Root::Home),
        (Some(d), Some(':'), c) if d.is_ascii_alphabetic() && sep(c) => {
            let s: String = chars.iter().take(16).collect();
            let lower = s.to_lowercase().replace('/', "\\").replace("\\\\", "\\");
            if lower[2..].starts_with("\\users\\") && lower.len() > 9 {
                Some(Root::Home)
            } else {
                Some(Root::Drive(d.to_ascii_uppercase()))
            }
        }
        (Some('\\'), Some('\\'), c) if name(c) || c == Some('\\') => Some(Root::Unc),
        (Some(slash @ ('/' | '\\')), c, _) if name(c) => {
            let s: String = chars.iter().take(16).collect::<String>().to_lowercase();
            let s = s.replace('\\', "/");
            let home = ["/home/", "/users/", "/var/home/", "/root"]
                .iter()
                .any(|h| s.starts_with(h));
            // A lone `\` starts a path only before a name with a separator
            // after it (`\Users\…`), not an escape (`\n`).
            let rooted = slash == '/' || s[1..].contains('/');
            match (home, rooted) {
                (true, _) => Some(Root::Home),
                (false, true) => Some(Root::Slash),
                (false, false) => None,
            }
        }
        _ => None,
    }
}

/// 4 for the `\\?\` or `\\.\` that starts `chars`, else 0.
fn verbatim_len(chars: &[char]) -> usize {
    let head: String = chars.iter().take(4).collect();
    if head == "\\\\?\\" || head == "\\\\.\\" {
        4
    } else {
        0
    }
}

/// `%NAME%`, `$NAME`, `${NAME}` or `$env:NAME` at the start of `chars`: the
/// name and how many characters it takes.
fn variable_at(chars: &[char]) -> Option<(String, usize)> {
    let name_len = |from: usize| {
        let n = chars[from.min(chars.len())..]
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric() || **c == '_')
            .count();
        let starts = chars
            .get(from)
            .is_some_and(|c| c.is_ascii_alphabetic() || *c == '_');
        (starts && n > 0).then_some(n)
    };
    let name = |from: usize, n: usize| chars[from..from + n].iter().collect::<String>();
    let text: String = chars
        .iter()
        .take(5)
        .collect::<String>()
        .to_ascii_lowercase();
    let (from, close) = match chars.first()? {
        '%' => (1, Some('%')),
        '$' if text.starts_with("$env:") => (5, None),
        '$' if chars.get(1) == Some(&'{') => (2, Some('}')),
        '$' => (1, None),
        _ => return None,
    };
    let n = name_len(from)?;
    match close {
        Some(c) if chars.get(from + n) == Some(&c) => Some((name(from, n), from + n + 1)),
        Some(_) => None,
        None => Some((name(from, n), from + n)),
    }
}

/// A path that starts at a folder ("Documents/Will.pdf", `reports\2026\x`):
/// a word, a separator and a name, then a known folder first, a second
/// separator in the first word, or a file's extension. "and/or", "12/25" and
/// "TCP/IP" are words.
fn relative_at(chars: &[char]) -> Option<Root> {
    let first = chars.first()?;
    let dotted = *first == '.' && matches!(chars.get(1), Some('/' | '\\' | '.'));
    if !first.is_alphabetic() && !dotted {
        return None;
    }
    let word: String = chars.iter().take_while(|c| !c.is_whitespace()).collect();
    let seps = word.matches(['/', '\\']).count();
    let at = word.find(['/', '\\'])?;
    let after = word[at + 1..].chars().next();
    if !after.is_some_and(|c| c.is_alphanumeric() || "._~-".contains(c)) {
        return None;
    }
    let folder = FOLDERS.contains(&word[..at].to_lowercase().as_str());
    let len = path_len(chars, None);
    let span: String = chars[..len].iter().collect();
    let file = span.rsplit(['/', '\\']).next().unwrap_or_default();
    let named = extension(file).is_some();
    (dotted || folder || seps >= 2 || named || word[..at].contains('.')).then_some(Root::Relative)
}

/// How many characters of `chars` (which start with a path) the path takes:
/// up to a character no Windows file name holds, a line's end, ": " (the
/// message after it), or the quote or bracket that opened it.
fn path_len(chars: &[char], opened_by: Option<char>) -> usize {
    let closer = match opened_by {
        Some('\'') => Some('\''),
        Some('(') => Some(')'),
        Some('[') => Some(']'),
        _ => None,
    };
    let mut n = 0;
    while n < chars.len() {
        let c = chars[n];
        let next = chars.get(n + 1);
        let message = c == ':' && next.is_none_or(|c| c.is_whitespace());
        // "Harold's will.pdf": an apostrophe inside a word does not close.
        let closes = Some(c) == closer && (c != '\'' || next.is_none_or(|c| !c.is_alphanumeric()));
        // A web address after a space is its own thing, cut by `url_at`.
        let address_next = c.is_whitespace() && url_at(&chars[n + 1..]).is_some();
        if PATH_END.contains(&c) || closes || message || address_next {
            break;
        }
        n += 1;
    }
    // A sentence's full stop or comma is not part of it.
    while n > 0 && matches!(chars[n - 1], '.' | ',' | ';' | ' ' | '!') {
        n -= 1;
    }
    n
}

/// A query or fragment left right after a cut path (`?token=…`, `#frag`): it
/// goes too, up to the next space, since it can carry a token.
fn query_len(chars: &[char]) -> usize {
    match chars.first() {
        Some('?' | '#' | '&') => chars.iter().take_while(|c| !c.is_whitespace()).count(),
        _ => 0,
    }
}

/// `span` (a whole path) as the report shows it: its root, `…` for the
/// folders and file name, and the extension: `~/…/*.pdf`.
pub(super) fn shorten(span: &str, root: Root) -> String {
    let span = ["\\\\?\\UNC\\", "\\\\?\\", "\\\\.\\"]
        .iter()
        .find_map(|p| span.strip_prefix(p))
        .unwrap_or(span);
    let sep = match (span.contains('/'), span.contains('\\')) {
        (true, false) => '/',
        (false, true) => '\\',
        _ if matches!(root, Root::Drive(_) | Root::Unc) => '\\',
        _ => '/',
    };
    let parts: Vec<&str> = span.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    if root == Root::Home && parts.len() <= home_parts(&parts) {
        return "~".to_string();
    }
    let head = match root {
        Root::Home => format!("~{sep}"),
        Root::Slash => sep.to_string(),
        Root::Relative => String::new(),
        Root::Unc => "\\\\".to_string(),
        Root::Drive(d) => format!("{d}:{sep}"),
    };
    let file = parts.last().copied().unwrap_or_default();
    match extension(file) {
        Some(ext) => format!("{head}…{sep}*.{ext}"),
        None => format!("{head}…"),
    }
}

/// How many of a home path's `parts` name the home folder: `~`; `home`,
/// `<name>`; `var`, `home`, `<name>`; `root`; `C:`, `Users`, `<name>`.
fn home_parts(parts: &[&str]) -> usize {
    let first = parts.first().map(|p| p.to_lowercase()).unwrap_or_default();
    match first.as_str() {
        "~" => 1,
        "root" => 1,
        f if f.starts_with(['%', '$']) => 1,
        "var" => 3,
        f if f.ends_with(':') => 3,
        _ => 2,
    }
}

/// The extension of the file name in `name` (`pdf` of "Last Will.pdf"):
/// the last `.` followed by 1 to 8 letters or digits that end a word.
fn extension(name: &str) -> Option<String> {
    let chars: Vec<char> = name.chars().collect();
    (0..chars.len()).rev().find_map(|i| {
        if chars[i] != '.' || i == 0 {
            return None;
        }
        let ext: String = chars[i + 1..]
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        let ends = chars
            .get(i + 1 + ext.len())
            .is_none_or(|c| !c.is_alphanumeric());
        (ends && (1..=8).contains(&ext.len()) && ext.chars().any(|c| c.is_ascii_alphabetic()))
            .then(|| ext.to_lowercase())
    })
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
