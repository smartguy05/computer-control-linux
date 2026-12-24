//! Words that only say where, how or which ("do that here", "use Chrome", "the
//! 64-bit one"): they go on with what he asked for a moment ago, though we asked
//! nothing, and keep the download he asked for there. Whole or not at all:
//! "use Chrome to look up flights" is a request of its own.

use super::redirect::{brings_here, made_of};
use super::words;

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
    "no",
    "yes",
    "yeah",
    "okay",
    "ok",
    "please",
    "actually",
    "wait",
    "sorry",
    "just",
    "instead",
    "now",
    "thanks",
    "i want",
    "i meant",
    "i mean",
    "i'd like",
    "can you",
    "could you",
    "get",
    "take",
];

/// Whether `text` says only that.
pub(super) fn goes_on_with_it(text: &str) -> bool {
    let w = words(text);
    let number = |w: &str| w.chars().all(|c| c.is_ascii_digit());
    let names = |of: &[&str]| of.iter().any(|p| super::has(&w, p));
    brings_here(text, "")
        || names(USING) && made_of(&w, &[WITH], &[USING, AROUND], |_| false)
        || made_of(&w, &[ONE], &[WHICH, AROUND], number) && w.len() > 1
}
