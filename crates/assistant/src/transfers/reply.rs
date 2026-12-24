//! What of a turn's end line is about the download or copy it started: that
//! is held until the files say how it ended. The rest is his answer ("It is
//! version 15.2.") and is said at once.

use cc_core::spoken;

/// It still goes on.
const GOING: &[&str] = &[
    "downloading",
    "copying",
    "unpacking",
    "extracting",
    "transferring",
    "in progress",
    "under way",
    "underway",
    "when it's done",
    "when it is done",
    "when it's ready",
    "will be ready",
    "minutes left",
    "minute left",
];

/// The same, when the words around it are about a download or copy: "still
/// version 15.2" is not.
const MAYBE_GOING: &[&str] = &[
    "remaining",
    "still ",
    "started",
    "has begun",
    "not finished",
    "not done",
    "not complete",
    "not ready",
];

/// It did not come to it: nothing is held back for that.
const FAILED: &[&str] = &[
    "could not",
    "couldn't",
    "can't",
    "cannot",
    "unable",
    "failed",
    "did not",
    "didn't",
    "is not ",
    "isn't",
    "was not",
    "wasn't",
    "no download",
];

/// It is done, as far as the model knows.
const DONE: &[&str] = &[
    "download",
    "copied",
    "unpacked",
    "extracted",
    "transferred",
    "here it is",
    "here you go",
];

/// The same, when the words around it are about a download or copy.
const MAYBE_DONE: &[&str] = &[
    "saved", "moved", "there", "ready", "all set", "complete", "finished", "done",
];

/// The thing it is about.
const THINGS: &[&str] = &["download", "copy", "copies", "file"];

/// Where a download is named and nothing said of it.
const PLACES: &[&str] = &[
    "download page",
    "download link",
    "download site",
    "downloads page",
];

/// A sentence this short names no thing: "It is done.", "Both are ready."
const SHORT: usize = 5;

fn has(text: &str, any: &[&str]) -> bool {
    let text = text.to_lowercase().replace('’', "'");
    any.iter().any(|w| text.contains(w))
}

/// Whether `reply` says that it still goes on ("is downloading, with about a
/// minute remaining"): no end line, neither once it is done nor before.
pub(crate) fn says_unfinished(reply: &str) -> bool {
    has(reply, GOING) || has(reply, MAYBE_GOING)
}

fn is_about_it(sentence: &str) -> bool {
    let mut said = sentence.to_lowercase();
    for place in PLACES {
        said = said.replace(place, "page");
    }
    let near = has(&said, THINGS) || said.split_whitespace().count() <= SHORT;
    let going = has(&said, GOING) || near && has(&said, MAYBE_GOING);
    let done = has(&said, DONE) || near && has(&said, MAYBE_DONE);
    going || done && !has(&said, FAILED)
}

/// The sentences of `reply` about the download or copy, and the others.
pub(super) fn split(reply: &str) -> (String, String) {
    let (about, rest): (Vec<&str>, Vec<&str>) = spoken::sentences(reply)
        .into_iter()
        .partition(|s| is_about_it(s));
    (about.join(" "), rest.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_that_is_out_of_date_is_told_from_an_end() {
        for old in [
            "The FreeBSD 15.2 ISO is downloading in Chrome, with about a minute remaining.",
            "I started the download.",
            "I’ll tell you when it’s ready.",
        ] {
            assert!(says_unfinished(old), "{old}");
        }
        for end in ["Here it is.", "The checksum matches.", "I downloaded it."] {
            assert!(!says_unfinished(end), "{end}");
        }
    }

    #[test]
    fn what_he_asked_besides_the_download_is_not_held() {
        for (reply, rest) in [
            (
                "It is version 15.2, released in December.",
                "It is version 15.2, released in December.",
            ),
            (
                "It is version 15.2. The ISO is downloading now.",
                "It is version 15.2.",
            ),
            ("The site is down.", "The site is down."),
            (
                "I could not download it: the site is down.",
                "I could not download it: the site is down.",
            ),
            (
                "It is still the version from December. I started the download.",
                "It is still the version from December.",
            ),
            (
                "The download page lists 15.2 as the newest one.",
                "The download page lists 15.2 as the newest one.",
            ),
            ("I downloaded the FreeBSD ISO.", ""),
            ("Done.", ""),
            ("Here it is.", ""),
            ("Your photos are copying.", ""),
            ("Both are ready.", ""),
            ("", ""),
        ] {
            assert_eq!(split(reply).1, rest, "{reply}");
        }
        let both = "It is version 15.2.\n\nI downloaded it.";
        let (about, rest) = split(both);
        assert_eq!(
            (&*about, &*rest),
            ("I downloaded it.", "It is version 15.2.")
        );
    }
}
