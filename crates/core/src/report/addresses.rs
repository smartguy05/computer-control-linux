//! Web addresses in report text, cut to their scheme and host: with a scheme
//! (`https://bank.example/acct?token=…` → `https://bank.example/…`), without
//! one (`www.bank.example/reset?token=…` → `www.bank.example/…`), and URIs
//! with no host (`ms-settings:display` → `ms-settings:…`). `file://`
//! addresses are paths (`paths.rs`).

use super::paths::{Root, root_at, shorten};

/// Characters that end a web address.
const URL_END: &[char] = &['"', '\'', '`', '<', '>', ')', ']', '}', '|', '\n', '\r'];

/// Top-level domains an address without a scheme may end in. Anything else
/// followed by `/` is taken for a path, which is cut harder.
const TLDS: &[&str] = &[
    "com",
    "org",
    "net",
    "edu",
    "gov",
    "mil",
    "int",
    "info",
    "biz",
    "io",
    "co",
    "uk",
    "us",
    "ca",
    "au",
    "nz",
    "ie",
    "de",
    "fr",
    "es",
    "it",
    "nl",
    "be",
    "ch",
    "at",
    "se",
    "no",
    "dk",
    "fi",
    "pl",
    "pt",
    "jp",
    "cn",
    "in",
    "br",
    "mx",
    "ru",
    "eu",
    "app",
    "dev",
    "ai",
    "me",
    "tv",
    "online",
    "site",
    "local",
    "lan",
    "home",
    "example",
    "test",
    "localhost",
];

/// A web address at the start of `chars`: its length in characters and its
/// short form (`scheme://host`, with `/…` when anything followed the host).
pub(super) fn url_at(chars: &[char]) -> Option<(usize, String)> {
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
        return bare_url_at(chars);
    }
    let len = address_len(chars, scheme_len + 3);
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
    Some((len, format!("{scheme}://{}", host_and_more(&rest))))
}

/// An address without a scheme: `www.<host>`, or a host whose last label is
/// one of [`TLDS`] followed by `/` or `?`.
fn bare_url_at(chars: &[char]) -> Option<(usize, String)> {
    let host_len = chars
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
        .count();
    let host: String = chars[..host_len].iter().collect();
    let host = host.trim_end_matches('.');
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 || labels.iter().any(|l| l.is_empty()) {
        return None;
    }
    let tld = labels.last()?.to_ascii_lowercase();
    let www = labels[0].eq_ignore_ascii_case("www");
    let followed = matches!(chars.get(host.chars().count()), Some('/' | '?'));
    if !(www || (followed && TLDS.contains(&tld.as_str()))) {
        return None;
    }
    let len = address_len(chars, host.chars().count());
    let all: String = chars[..len].iter().collect();
    Some((len, host_and_more(&all)))
}

/// How far an address that starts `chars` goes (its host from `from`): to
/// whitespace or a closing character, without a sentence's punctuation.
fn address_len(chars: &[char], from: usize) -> usize {
    let mut len = chars
        .iter()
        .take_while(|c| !c.is_whitespace() && !URL_END.contains(c))
        .count();
    while len > from && matches!(chars[len - 1], '.' | ',' | ';' | ':' | '!') {
        len -= 1;
    }
    len.max(from.min(chars.len()))
}

/// `host/…` of `host/path?query` (no user name or password; `/…` only when
/// something followed the host).
fn host_and_more(rest: &str) -> String {
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    let host = host.rsplit('@').next().unwrap_or(host);
    let more = &rest[end..];
    let more = if more.is_empty() || more == "/" {
        ""
    } else {
        "/…"
    };
    format!("{host}{more}")
}

/// `ms-settings` of "ms-settings:display": a URI without `//` (no host).
pub(super) fn opaque_scheme(target: &str) -> Option<&str> {
    let (scheme, rest) = target.split_once(':')?;
    let ok = scheme.len() >= 2
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        && !rest.starts_with(['/', '\\']);
    ok.then_some(scheme)
}
