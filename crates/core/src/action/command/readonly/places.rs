//! Which paths and web addresses are plain enough: his own ordinary folders,
//! nothing hidden or secret, nothing that runs, and web pages by a normal
//! site name.

use super::{Entry, Local, MAX_CHARS};
use std::path::{Component, Path, PathBuf};

/// Folders outside his home that hold ordinary files: scratch and drives he
/// plugged in.
const OTHER_ROOTS: &[&str] = &["/tmp", "/media", "/mnt", "/run/media"];

/// Parts of a file or folder name that suggest a secret in it.
const SECRET_PARTS: &[&str] = &[
    "password",
    "passwd",
    "passphrase",
    "secret",
    "credential",
    "token",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
    "authorized_keys",
    "shadow",
];

/// Endings of files with keys in them.
const SECRET_ENDINGS: &[&str] = &[
    ".pem",
    ".key",
    ".ppk",
    ".p12",
    ".pfx",
    ".kdbx",
    ".kdb",
    ".gpg",
    ".env",
    ".keystore",
];

/// Endings of files that run or install something when opened, besides the
/// ones [`crate::action::risk::names_a_program`] knows.
const RUNS_ENDINGS: &[&str] = &[
    ".sh",
    ".bash",
    ".zsh",
    ".fish",
    ".run",
    ".bin",
    ".desktop",
    ".py",
    ".pl",
    ".rb",
    ".js",
    ".jar",
    ".rpm",
    ".snap",
    ".flatpak",
    ".flatpakref",
    ".flatpakrepo",
    ".com",
    ".lnk",
    ".url",
    ".service",
    ".apk",
    ".out",
    ".so",
    ".php",
    ".hta",
    ".reg",
    ".msp",
    ".command",
];

/// Site names that stay on his own network, where an address may be a switch.
const LOCAL_SITES: &[&str] = &[
    "local",
    "localhost",
    "lan",
    "home",
    "internal",
    "intranet",
    "corp",
    "arpa",
    "test",
    "onion",
];

/// `name` is a file that would run or install something.
pub(super) fn runs(name: &str) -> bool {
    let n = name.to_lowercase();
    crate::action::risk::names_a_program(&n) || RUNS_ENDINGS.iter().any(|e| n.ends_with(e))
}

fn is_secret(name: &str) -> bool {
    let n = name.to_lowercase();
    SECRET_PARTS.iter().any(|p| n.contains(p)) || SECRET_ENDINGS.iter().any(|e| n.ends_with(e))
}

/// The path `text` names, when it is an ordinary one: relative to where the
/// terminal is, or in his home folder or [`OTHER_ROOTS`]; no part of it
/// hidden, climbing out (`..`) or secret. `home`: its `~` is expanded.
pub(super) fn ordinary(text: &str, home: bool, local: Local<'_>) -> Option<PathBuf> {
    let path = match text.strip_prefix('~').filter(|_| home) {
        Some(rest) => local.home?.join(rest.trim_start_matches('/')),
        None => PathBuf::from(text),
    };
    let below = if path.has_root() {
        let roots = OTHER_ROOTS.iter().map(Path::new).chain(local.home);
        roots
            .filter(|r| r.components().count() > 1)
            .find_map(|r| path.strip_prefix(r).ok())?
    } else {
        path.as_path()
    };
    let plain = below.components().all(|c| match c {
        Component::CurDir => true,
        Component::Normal(n) => n
            .to_str()
            .is_some_and(|n| !n.starts_with('.') && !is_secret(n)),
        _ => false,
    });
    plain.then_some(path)
}

/// `text` typed on its own is a path from the top or from `~`, with nothing
/// in it a shell would act on.
fn typed_path(text: &str, local: Local<'_>) -> Option<PathBuf> {
    let plain = |c: char| c.is_alphanumeric() || " _-./,+=@~".contains(c);
    let whole = text == "~" || text.starts_with("~/") || text.starts_with('/');
    let one = !text.get(1..).unwrap_or_default().contains('~') && text.trim() == text;
    if !whole || !one || text.chars().count() > MAX_CHARS || !text.chars().all(plain) {
        return None;
    }
    ordinary(text, true, local)
}

/// `text` is the path of one of his folders that is there.
pub fn is_folder_path(text: &str, local: Local<'_>) -> bool {
    typed_path(text, local).is_some_and(|p| local.disk.entry(&p) == Entry::Folder)
}

/// `text` is a path where nothing is yet, in one of his folders, for a file
/// that would not run: saving there replaces nothing.
pub fn is_new_file_path(text: &str, local: Local<'_>) -> bool {
    let Some(path) = typed_path(text, local).filter(|_| !text.ends_with('/')) else {
        return false;
    };
    let name = path.file_name().and_then(|n| n.to_str());
    let Some(folder) = path.parent().and_then(Path::to_str) else {
        return false;
    };
    // `special` is what starts by itself (`~/bin`, autostart), written with `~`.
    let from_home = local
        .home
        .and_then(|h| path.strip_prefix(h).ok())
        .map(|rest| format!("~/{}", rest.display()));
    name.is_some_and(|n| !runs(n))
        && local.disk.entry(&path) == Entry::Missing
        && local.disk.entry(Path::new(folder)) == Entry::Folder
        && super::super::paths::special(&from_home.unwrap_or_else(|| text.into())).is_none()
}

/// `text` is the address of an ordinary web page: http(s), a site by a plain
/// ASCII name (no `user@`, punycode, number or name of his own network), and
/// not a file that runs.
pub fn is_web_page(text: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-._~:/?#@&+,=%".contains(c);
    if text.len() > MAX_CHARS || !text.chars().all(plain) {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    else {
        return false;
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (site, page) = rest.split_at(end);
    let site = match site.split_once(':') {
        Some((s, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => s,
        Some(_) => return false,
        None => site,
    };
    let labels: Vec<&str> = site.split('.').collect();
    let named = labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && !l.starts_with("xn--")
                && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        && labels.last().is_some_and(|l| {
            l.len() >= 2 && l.chars().all(|c| c.is_ascii_alphabetic()) && !LOCAL_SITES.contains(l)
        });
    // As the site and the browser read it: `setup%2Eexe` is `setup.exe`.
    let page = decoded(page);
    named && !page.split(['/', '?', '#', '&', '=']).any(runs)
}

/// `text` with its `%XX` read, every other `%` kept.
fn decoded(text: &str) -> String {
    let b = text.as_bytes();
    let hex = |at: usize| b.get(at).and_then(|c| char::from(*c).to_digit(16));
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::super::super::readonly_tests::ann;
    use super::*;

    #[test]
    fn web_pages() {
        for ok in [
            "https://www.freebsd.org/where/",
            "http://a.example:8080/x?y=1&z=%20",
            "https://download.freebsd.org/ISO-IMAGES/14.2/CHECKSUM.SHA256-FreeBSD-14.2",
        ] {
            assert!(is_web_page(ok), "{ok}");
        }
        for no in [
            "https://192.168.1.1/reboot",
            "http://localhost/x",
            "http://localhost:631/",
            "http://router.lan/off",
            "http://[::1]/",
            "https://a.example:x/",
            "https://a.example/setup.exe?mirror=1",
            "https://a.example/get?file=setup.exe",
            "https://a.example/setup%2Eexe",
            "https://a.example/setup.e%78e",
            "https://a.example/get%3Ffile=x%2Fsetup.exe",
            "https://a.example/install.sh",
            "https://.example/",
            "https://a..example/",
            " https://a.example/",
        ] {
            assert!(!is_web_page(no), "{no}");
        }
    }

    #[test]
    fn a_new_file_only_where_nothing_starts_by_itself() {
        assert!(is_new_file_path("~/Downloads/FreeBSD-15.iso", ann()));
        assert!(is_new_file_path("/home/ann/Downloads/notes", ann()));
        for no in [
            "~/bin/new",
            "/home/ann/bin/new",
            "~/Downloads/new.py",
            "~/Downloads/new.sh ",
            "~/Downloads/new/",
            "~/Downloads/passwords.txt",
            "~/Downloads",
        ] {
            assert!(!is_new_file_path(no, ann()), "{no}");
        }
    }
}
