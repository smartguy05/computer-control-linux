//! File paths and web addresses out of problem reports. A path names the user
//! (`/home/harold`, `C:\Users\Harold`) and private files ("Last Will - Harold
//! Smith.pdf"); a web address's path and query can carry tokens and private
//! ids. So:
//!
//! - a path keeps only where it starts (`~` for a home folder, else `/`, the
//!   drive or `\\`) and its file's extension: `~/…/*.pdf`, `C:\…\*.docx`;
//! - a web address keeps its scheme and host: `https://bank.example/…`;
//! - an `open` step's target that is neither keeps at most its extension
//!   (`*.pdf`), or becomes [`A_FILE`].
//!
//! Text is never parsed for meaning: anything that looks like a path is cut,
//! and where a path ends is guessed generously (file names have spaces), so a
//! report may lose a few words after a path but never keeps a file's name.

/// What an `open` target with nothing worth keeping becomes.
pub(super) const A_FILE: &str = "[a file]";

/// Characters after which a path or web address may start.
const BEFORE: &[char] = &['(', '[', '{', '"', '\'', '`', '<', '=', ',', ';', ':'];

/// Characters that end a path (none of them is allowed in a Windows file
/// name; `*` is, in what this module writes).
const PATH_END: &[char] = &['"', '`', '\n', '\r', '<', '>', '|', '?'];

/// Characters that end a web address.
const URL_END: &[char] = &['"', '\'', '`', '<', '>', ')', ']', '}', '|', '\n', '\r'];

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
            if let Some(root) = root_at(&chars[i..]) {
                let opened_by = (i > 0).then(|| chars[i - 1]);
                let len = path_len(&chars[i..], opened_by);
                let span: String = chars[i..i + len].iter().collect();
                out.push_str(&shorten(&span, root));
                i += len;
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
    if let Some((len, short)) = url_at(&chars) {
        return format!(
            "{short}{}",
            without_paths(&t[t.len() - tail_bytes(&chars, len)..])
        );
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

/// Bytes of `chars` after the first `len` characters.
fn tail_bytes(chars: &[char], len: usize) -> usize {
    chars[len..].iter().map(|c| c.len_utf8()).sum()
}

/// A web address at the start of `chars`: its length in characters and its
/// short form (`scheme://host`, with `/…` when anything followed the host).
/// `file://` addresses are paths.
fn url_at(chars: &[char]) -> Option<(usize, String)> {
    let first = chars.first()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let scheme_len = chars
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        .count();
    let after: String = chars[scheme_len..].iter().take(3).collect();
    if scheme_len < 2 || after != "://" {
        return None;
    }
    let mut len = chars
        .iter()
        .take_while(|c| !c.is_whitespace() && !URL_END.contains(c))
        .count();
    // A sentence's punctuation is not part of it.
    while len > scheme_len + 3 && matches!(chars[len - 1], '.' | ',' | ';' | ':' | '!') {
        len -= 1;
    }
    let scheme: String = chars[..scheme_len].iter().collect();
    let rest: String = chars[scheme_len + 3..len].iter().collect();
    if scheme.eq_ignore_ascii_case("file") {
        let path = rest.trim_start_matches('/');
        let path = if path.chars().nth(1) == Some(':') {
            path.to_string()
        } else {
            format!("/{path}")
        };
        let root = root_at(&path.chars().collect::<Vec<_>>()).unwrap_or(Root::Slash);
        return Some((len, format!("file://{}", shorten(&path, root))));
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    // No user name or password.
    let host = host.rsplit('@').next().unwrap_or(host);
    let more = &rest[end..];
    let more = if more.is_empty() || more == "/" {
        ""
    } else {
        "/…"
    };
    Some((len, format!("{scheme}://{host}{more}")))
}

/// Where a path starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Root {
    /// A home folder (`~`, `/home/<name>`, `/Users/<name>`, `C:\Users\<name>`).
    Home,
    /// `/` (not a home folder).
    Slash,
    /// `\\server`.
    Unc,
    /// A drive letter.
    Drive(char),
}

/// The root of a path at the start of `chars`, if one starts there.
fn root_at(chars: &[char]) -> Option<Root> {
    let at = |n: usize| chars.get(n).copied();
    let sep = |c: Option<char>| matches!(c, Some('/' | '\\'));
    let name = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || "._~-$".contains(c));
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
        (Some('/'), c, _) if name(c) => {
            let s: String = chars.iter().take(16).collect::<String>().to_lowercase();
            let home = ["/home/", "/users/", "/var/home/", "/root"]
                .iter()
                .any(|h| s.starts_with(h));
            Some(if home { Root::Home } else { Root::Slash })
        }
        _ => None,
    }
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
        if PATH_END.contains(&c) || closes || message {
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

/// `span` (a whole path) as the report shows it: its root, `…` for the
/// folders and file name, and the extension: `~/…/*.pdf`.
fn shorten(span: &str, root: Root) -> String {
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
        Root::Slash => "/".to_string(),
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

/// `ms-settings` of "ms-settings:display": a URI without `//` (no host).
fn opaque_scheme(target: &str) -> Option<&str> {
    let (scheme, rest) = target.split_once(':')?;
    let ok = scheme.len() >= 2
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        && !rest.starts_with(['/', '\\']);
    ok.then_some(scheme)
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
