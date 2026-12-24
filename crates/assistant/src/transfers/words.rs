//! What he hears and sees at the end of a download or copy.
//!
//! A file's name can come from a web page. It is never spoken, and in the
//! notification it is plain text on one line, cut when long, after words of
//! ours.

use cc_core::spoken;
use cc_core::transfer::{Ended, How, Kind};
use cc_tools::handoff::result::folder_words;
use std::path::Path;

/// The key of the notification's one button. It shows the file in its folder
/// (`AppLauncher::show_in_folder`), never opening the file.
pub const OPEN_FOLDER: &str = "folder=Open folder";

/// Longest file name shown, in characters.
pub const MAX_NAME: usize = 80;
/// Longest folder's words shown. An unpacked folder's name is untrusted too.
const MAX_FOLDER: usize = 40;

/// Most words of the thing's name.
const THING_WORDS: usize = 5;

/// The desktop notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub body: String,
    /// [`OPEN_FOLDER`], when there is a finished file.
    pub buttons: Vec<String>,
}

/// What he called the thing in `request`, to name its download by: "free BSD
/// ISO" of "download the free BSD ISO". `None` when he named nothing, or
/// nothing short that can be said. Only ever his own words: never call it with
/// a request the model wrote (`cc_core::workers::is_model_worded`).
pub fn thing(request: &str) -> Option<String> {
    /// Before the name.
    const LEADING: &[&str] = &[
        "the", "a", "an", "me", "my", "this", "that", "these", "those",
    ];
    /// Where the name is over.
    const AFTER: &[&str] = &[
        "and", "then", "for", "from", "to", "into", "in", "on", "onto", "at", "when", "while",
        "so", "please", "now", "here", "there", "again", "with", "using", "via", "but", "if",
        "because",
    ];
    /// They name nothing.
    const VAGUE: &[&str] = &[
        "it",
        "them",
        "one",
        "that",
        "this",
        "which",
        "who",
        "something",
        "anything",
        "file",
        "files",
        "stuff",
        "thing",
        "things",
        "all",
        "everything",
    ];
    // Only what he said himself: a task brought here quotes more below it.
    let line = request.lines().next()?;
    let mut words = line.split_whitespace();
    let bare = |w: &str| {
        w.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    words.find(|w| bare(w) == "download")?;
    let mut name: Vec<&str> = Vec::new();
    for word in words.skip_while(|w| LEADING.contains(&bare(w).as_str())) {
        let plain = bare(word);
        // A bracket holds what was asked and answered since (`Asked::task`).
        if AFTER.contains(&plain.as_str()) || word.starts_with('(') {
            break;
        }
        if VAGUE.contains(&plain.as_str()) || word.contains(['/', '\\', '~', '<', '>']) {
            return None;
        }
        let ends = word.ends_with([',', '.', ';', ':', '!', '?']);
        name.push(word.trim_matches(|c: char| ",.;:!?\"'“”‘’()".contains(c)));
        if ends {
            break;
        }
    }
    let name = name.join(" ");
    let short = (1..=THING_WORDS).contains(&name.split_whitespace().count());
    (short && spoken::speakable(&name) == name).then_some(name)
}

/// The one spoken line, at most `cc_core::spoken::MAX_WORDS` words. `thing`:
/// [`thing`]. Never a file's name.
pub fn spoken(ended: &Ended, thing: Option<&str>) -> String {
    let what = noun(ended.kind);
    let count = ended.files.len();
    match (ended.how, ended.kind) {
        (How::Finished, Kind::Download) if count > 1 => {
            format!("Your {count} downloads are ready.")
        }
        (How::Finished, Kind::Download) => thing
            .and_then(|t| spoken::naming("Your", t, "download is ready"))
            .unwrap_or_else(|| "Your download is ready.".into()),
        (How::Finished, Kind::Copy) if count > 1 => format!("Your {count} files are copied."),
        (How::Finished, Kind::Copy) => "Your file is copied.".into(),
        (How::DiskFull, _) => format!("The {what} stopped: the disk is full."),
        (How::TooLong, _) => format!("The {what} is still not done. I stopped watching it."),
        (How::Vanished | How::Stalled, _) => format!("The {what} stopped partway."),
        (How::Nothing, _) => String::new(),
    }
}

fn noun(kind: Kind) -> &'static str {
    match kind {
        Kind::Download => "download",
        Kind::Copy => "copy",
    }
}

/// The notification; `home` for the folder's words.
pub fn notice(ended: &Ended, home: Option<&Path>) -> Notice {
    let title = match (ended.how, ended.kind) {
        (How::Finished, Kind::Download) => "Download ready",
        (How::Finished, Kind::Copy) => "Copy finished",
        (How::TooLong, Kind::Download) => "Download not done",
        (How::TooLong, Kind::Copy) => "Copy not done",
        (_, Kind::Download) => "Download stopped",
        (_, Kind::Copy) => "Copy stopped",
    }
    .to_string();
    let file = ended.files.first().filter(|_| ended.how == How::Finished);
    let Some(file) = file else {
        let body = spoken(ended, None);
        return Notice {
            title,
            body,
            buttons: vec![],
        };
    };
    let folder = folder_words(file, home.unwrap_or(Path::new("")));
    let what = match ended.files.len() {
        1 => shown(
            &file.file_name().unwrap_or_default().to_string_lossy(),
            MAX_NAME,
        ),
        n => format!("{n} files"),
    };
    Notice {
        title,
        body: format!("In {}: {what}", shown(&folder, MAX_FOLDER)),
        buttons: vec![OPEN_FOLDER.into()],
    }
}

/// `text` as plain text on one line of a notification, which shows markup: at
/// most `max` characters, nothing that turns the direction of the writing.
fn shown(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut length = 0;
    for c in text.chars() {
        let turns = matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{61c}');
        let mut one = [0; 4];
        let piece = match c {
            _ if turns => continue,
            c if c.is_control() => " ",
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            c => c.encode_utf8(&mut one),
        };
        length += piece.chars().count();
        if length >= max {
            out.push('…');
            break;
        }
        out.push_str(piece);
    }
    out
}

/// Whether `reply` says that it still goes on ("is downloading, with about a
/// minute remaining"): no end line once it is done.
pub(crate) fn says_unfinished(reply: &str) -> bool {
    let reply = reply.to_lowercase();
    [
        "downloading",
        "copying",
        "unpacking",
        "extracting",
        "remaining",
        "in progress",
        "still ",
        "under way",
        "underway",
        "started",
        "has begun",
        "when it's done",
        "when it is done",
        "will be ready",
        "minutes left",
        "minute left",
    ]
    .iter()
    .any(|w| reply.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_that_is_out_of_date_is_told_from_an_end() {
        for old in [
            "The FreeBSD 15.2 ISO is downloading in Chrome, with about a minute remaining.",
            "I started the download.",
        ] {
            assert!(says_unfinished(old), "{old}");
        }
        for end in ["Here it is.", "The checksum matches.", "I downloaded it."] {
            assert!(!says_unfinished(end), "{end}");
        }
    }
}
