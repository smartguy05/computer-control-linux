//! Words that only say where, how or which ("do that here", "use Chrome", "the
//! 64-bit one"): they go on with what he asked for a moment ago, though we asked
//! nothing, and keep the download he asked for there. Whole or not at all:
//! "use Chrome to look up flights" is a request of its own.

use super::redirect::{HERE, LEAD_INS, NOT_THERE, TASK, YES, brings_here, made_of, said_words};

/// What a step may be done with.
const WITH: &[&str] = &[
    "chrome",
    "google chrome",
    "chromium",
    "firefox",
    "edge",
    "microsoft edge",
    "brave",
    "opera",
    "vivaldi",
    "safari",
    "the browser",
    "my browser",
    "a browser",
    "the other browser",
    "a new tab",
    "a new window",
];
const USING: &[&str] = &["use", "using", "with", "in", "do it", "do that", "do this"];
/// What picks one of several files.
const ONE: &[&str] = &["one", "version", "release", "edition"];
const WHICH: &[&str] = &[
    "the", "that", "this", "latest", "newest", "current", "stable", "older", "other", "first",
    "second", "third", "last", "smaller", "smallest", "bigger", "larger", "full", "bit", "amd64",
    "arm64", "x64", "x86", "i386", "aarch64", "intel", "amd", "arm", "windows", "linux", "mac",
];
const AROUND: &[&str] = &[
    "do", "and", "for it", "for that", "for this", "i want", "i meant", "i mean", "i'd like",
    "get", "take",
];

/// The earlier request's own words for the file, which may pick one too ("the
/// 64-bit ISO").
const FILE: &[&str] = &["iso", "image", "img", "file", "installer", "pdf", "zip"];

/// Whether `text` says only that, `earlier` being the words he said before it.
/// Where, with what and which may come together ("do that here in Chrome").
pub(super) fn goes_on_with_it(text: &str, earlier: &[String]) -> bool {
    let w = said_words(text);
    let number = |w: &[String]| usize::from(w[0].chars().all(|c| c.is_ascii_digit()));
    let names = |of: &[&str]| of.iter().any(|p| super::has(&w, p));
    let file: Vec<&str> = FILE
        .iter()
        .copied()
        .filter(|f| earlier.iter().any(|e| e == f))
        .collect();
    let says = made_of(
        &w,
        &[HERE, NOT_THERE, WITH, ONE, &file],
        &[LEAD_INS, YES, TASK, USING, WHICH, AROUND],
        number,
    );
    // "Chrome" alone says nothing to do with it.
    let whole = w.len() > 1 && (!names(WITH) || names(USING));
    brings_here(text, "") || says && whole
}
