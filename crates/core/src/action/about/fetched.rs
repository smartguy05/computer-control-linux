//! A step that downloads or saves a file, in words for a question: the file
//! or the site when the step names it, never an address or a path.

use super::Place;
use crate::action::risk::{Fetch, KEEP_REASON, fetch_of};
use crate::action::{Action, ActionKind};

/// A longer file name is not said.
const MAX_NAME: usize = 60;
/// Ends of site names ("freebsd.org"), which are no file's.
const SITES: &[&str] = &[
    "com", "org", "net", "io", "dev", "edu", "gov", "uk", "de", "eu", "fr", "ca", "au", "info",
];

/// What the step gets and from where, as far as its own words tell.
#[derive(Debug, Default, PartialEq)]
struct Named {
    file: Option<String>,
    /// "freebsd.org", or [`super::UNUSUAL_SITE`].
    site: Option<String>,
}

/// `text` as a file's name, when it is one that can be said.
fn file_name(text: &str) -> Option<String> {
    let (stem, ext) = text.rsplit_once('.')?;
    let ok = text.chars().count() <= MAX_NAME
        && stem.chars().any(char::is_alphanumeric)
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
        && (2..=8).contains(&ext.len())
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
        && ext.chars().any(|c| c.is_ascii_alphabetic())
        && !SITES.contains(&ext.to_lowercase().as_str());
    ok.then(|| text.to_string())
}

fn site_name(url: &str) -> Option<String> {
    match Place::site_of(url)? {
        Place::Site(s) => Some(s),
        Place::App(_) => None,
    }
}

fn named(text: &str) -> Named {
    let mut found = Named::default();
    for token in text.split_whitespace() {
        let token = token
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .trim_end_matches(|c: char| !c.is_alphanumeric() && c != '/');
        if let Some((_, rest)) = token.split_once("://") {
            let path = rest.split(['?', '#']).next().unwrap_or("");
            let last = path.split_once('/').and_then(|(_, p)| p.rsplit('/').next());
            found.site = found.site.or_else(|| site_name(token));
            // "index.html" is a page.
            let file = last.filter(|_| crate::action::risk::is_file_link(token));
            found.file = found.file.or_else(|| file.and_then(file_name));
            continue;
        }
        let last = token.rsplit(['/', '\\']).next().unwrap_or("");
        if let Some(name) = file_name(last) {
            found.file.get_or_insert(name);
        } else if !token.contains('/')
            && token
                .rsplit_once('.')
                .is_some_and(|(_, e)| SITES.contains(&e.to_lowercase().as_str()))
        {
            found.site = found
                .site
                .or_else(|| site_name(&format!("https://{token}")));
        }
    }
    found
}

/// "download report.pdf from example.com", "download a file from
/// freebsd.org", "save this file" (`unnamed`: said where the step names
/// neither); `None` for a step that fetches nothing.
pub(crate) fn words(action: &Action, previous: Option<&Action>, unnamed: &str) -> Option<String> {
    let verb = match fetch_of(action, previous)? {
        Fetch::Download => "download",
        Fetch::Save => "save",
        Fetch::Flagged => "keep",
    };
    let named = source(action, previous);
    Some(match (named.file, named.site) {
        (Some(f), Some(s)) => format!("{verb} {f} from {s}"),
        (Some(f), None) => format!("{verb} {f}"),
        (None, Some(s)) => format!("{verb} a file from {s}"),
        (None, None) => format!("{verb} {unnamed}"),
    })
}

/// The name of the file such a step gets, when it names one.
pub(crate) fn file(action: &Action, previous: Option<&Action>) -> Option<String> {
    source(action, previous).file
}

/// What the step's words, its link or the address typed before it name.
fn source(action: &Action, previous: Option<&Action>) -> Named {
    let source = match action.action {
        ActionKind::Tool => action.args.as_ref().and_then(|a| a["target"].as_str()),
        // What Enter goes to, not what the step calls it.
        ActionKind::Key if previous.is_some_and(|p| p.action == ActionKind::Type) => {
            previous.and_then(|p| p.text.as_deref())
        }
        _ => action.message.as_deref(),
    };
    named(&crate::memory::guard::redact(source.unwrap_or("")))
}

/// The whole spoken question for such a step on his own screen.
pub(crate) fn question(action: &Action, previous: Option<&Action>) -> Option<String> {
    let what = words(action, previous, "this file")?;
    let question = format!("Should I {what}?");
    Some(match fetch_of(action, previous) {
        Some(Fetch::Flagged) => format!("{KEEP_REASON} {question}"),
        _ => question,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_and_a_site_are_told_from_other_words() {
        for (text, file, site) in [
            ("Download report.pdf.", Some("report.pdf"), None),
            ("Save it as ~/Documents/a_b.odt", Some("a_b.odt"), None),
            ("Download it from freebsd.org", None, Some("freebsd.org")),
            ("Get https://a.org/x/index.html", None, Some("a.org")),
            ("Download FreeBSD 15.2 now", None, None),
            (
                "Download https://me:pw@b.org/c.zip?k=1",
                Some("c.zip"),
                Some("b.org"),
            ),
        ] {
            let n = named(text);
            assert_eq!(
                (n.file.as_deref(), n.site.as_deref()),
                (file, site),
                "{text}"
            );
        }
    }
}
