//! Whole-word matching, and the word lists behind [`super::Danger`] other
//! than money (in `money.rs`).
//!
//! Matching is on lowercase text and whole words only: "pay" does not match
//! "paypal" or "display", "order" does not match "reorder" or "orders".

/// Whether `phrase` (lowercase, may hold spaces) appears in `text` (lowercase)
/// as whole words.
pub(super) fn has(text: &str, phrase: &str) -> bool {
    text.match_indices(phrase).any(|(i, _)| {
        let before = text[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after = text[i + phrase.len()..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        before && after
    })
}

pub(super) fn any(text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| has(text, p))
}

/// Whether `phrase` appears in `text` as whole words and is not followed by a
/// word that makes it a place to look ("purchase history", "payment methods").
pub(super) fn has_act(text: &str, phrase: &str) -> bool {
    text.match_indices(phrase).any(|(i, _)| {
        text[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric())
            && text[i + phrase.len()..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric())
            && text[i + phrase.len()..]
                .split(|c: char| !c.is_alphanumeric())
                .find(|w| !w.is_empty())
                .is_none_or(|next| !LOOKING.contains(&next))
    })
}

pub(super) fn any_act(text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| has_act(text, p))
}

/// Words after "purchase" or "payment" that name a page, not an act.
const LOOKING: &[&str] = &[
    "history",
    "details",
    "date",
    "status",
    "settings",
    "options",
    "methods",
    "method",
    "summary",
    "records",
    "list",
    "page",
    "folder",
    "info",
    "information",
];

/// Deleting more than one thing, or for good.
pub(super) const DELETE_VERBS: &[&str] = &["delete", "erase", "wipe"];

/// Verbs that delete data only when "everything" or "data" goes with them
/// ("Remove everything", "Clear all data"), not "Remove the bold".
pub(super) const CLEAR_VERBS: &[&str] = &["remove", "clear"];
pub(super) const CLEAR_TARGETS: &[&str] = &["everything", "data", "all content", "all files"];

/// Whole disks: deleting, erasing or wiping one is for good.
pub(super) const DISKS: &[&str] = &["drive", "disk", "volume", "partition"];

/// What "reset" wipes ("Reset this PC", "Reset the phone"), not "Reset zoom".
pub(super) const RESET_TARGETS: &[&str] = &[
    "pc",
    "device",
    "phone",
    "computer",
    "laptop",
    "tablet",
    "factory",
    "settings",
    "everything",
];

/// Bare buttons that wipe data ("Click Reset", the Format dialog's "Format").
pub(super) const WIPE_BUTTONS: &[&str] = &["reset", "format", "wipe", "erase"];

/// A delete verb followed by a count above one ("delete 40 photos").
pub(super) fn deletes_many(text: &str) -> bool {
    let w: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    w.windows(2)
        .any(|p| DELETE_VERBS.contains(&p[0]) && p[1].parse::<u64>().is_ok_and(|n| n > 1))
}

/// "format" counts only with a disk to format, not text or cells.
pub(super) const FORMAT_TARGETS: &[&str] = &[
    "drive",
    "disk",
    "usb",
    "partition",
    "volume",
    "card",
    "stick",
];
pub(super) const BULK: &[&str] = &["all", "everything", "permanently", "forever"];
pub(super) const EMPTY_BIN: &[&str] = &[
    "empty the trash",
    "empty trash",
    "empty the bin",
    "empty bin",
    "empty recycle bin",
    "empty the recycle bin",
    "permanently delete",
    "delete permanently",
    "delete forever",
    "reset this pc",
    "factory reset",
    "clear browsing data",
    "erase all content",
    "delete account",
    "delete my account",
    "delete your account",
    "close account",
    "close my account",
    "close your account",
];

/// Installing or running a program.
pub(super) const SOFTWARE: &[&str] = &[
    "install",
    "installs",
    "installing",
    // Windows SmartScreen and User Account Control.
    "run anyway",
    "allow this app",
    "make changes to your device",
    "run the program",
    "run the downloaded",
    "user account control",
    // Browser extensions and flagged downloads.
    "add to chrome",
    "add to firefox",
    "add to edge",
    "add to browser",
    "add extension",
    "keep anyway",
    "keep dangerous file",
    "run setup",
    "run the setup",
    "run the installer",
];

/// Names of a program's or a download's file: opening one may run it, but a
/// checksum of one only reads it, and looking for one or downloading it runs
/// nothing (`fetching.rs`).
pub(super) const SOFTWARE_FILES: &[&str] = &[
    "installer",
    "downloaded file",
    "file you downloaded",
    "downloaded program",
    "downloaded installer",
    "downloaded app",
    "downloaded application",
    "downloaded setup",
    "setup file",
];

/// File endings of programs and installers.
pub(super) const PROGRAMS: &[&str] = &[
    ".exe",
    ".msi",
    ".msix",
    ".appx",
    ".bat",
    ".cmd",
    ".ps1",
    ".vbs",
    ".scr",
    ".dmg",
    ".pkg",
    ".deb",
    ".appimage",
];

/// A word that names a program file ("AnyDeskSetup.exe").
pub(super) fn names_program(text: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || "\"'()[],;".contains(c))
        .any(|w| {
            let w = w.trim_end_matches(['.', '!', '?', ':']);
            PROGRAMS.iter().any(|p| w.len() > p.len() && w.ends_with(p))
        })
}

/// Letting someone else control the computer.
pub(super) const REMOTE: &[&str] = &[
    "remote access",
    "remote desktop",
    "remote control",
    "remote support",
    "anydesk",
    "teamviewer",
    "quick assist",
    "quickassist",
    "ultraviewer",
    "rustdesk",
    "logmein",
    "splashtop",
    "screenconnect",
    "connectwise",
    "supremo",
    // Handing over a shared screen (Teams, Zoom, Quick Assist).
    "give control",
    "allow control",
    "request control",
    "take control",
    "share screen",
    "share your screen",
    "share my screen",
    "share the screen",
    "share entire screen",
    "screen sharing",
    "full control",
    "remote session",
    "remote assistance",
];

/// Typed commands that install software, delete in bulk or run a downloaded
/// script when Enter is pressed after them.
pub(super) const COMMANDS: &[&str] = &[
    "winget install",
    "choco install",
    "scoop install",
    "apt install",
    "apt-get install",
    "dnf install",
    "snap install",
    "flatpak install",
    "brew install",
    "pip install",
    "npm install",
    "msiexec",
    "rm -rf",
    "rm -fr",
    "rm -r ",
    "del /s",
    "del /q",
    "rd /s",
    "rmdir /s",
    "remove-item",
    "format c:",
    "mkfs",
    "dd if=",
    "| sh",
    "|sh",
    "| bash",
    "|bash",
    "| iex",
    "|iex",
    "iex(",
    "invoke-expression",
];

#[cfg(test)]
mod tests {
    use super::super::money::has_amount;
    use super::*;

    #[test]
    fn whole_words() {
        assert!(has("click pay", "pay"));
        assert!(has("pay £20", "pay"));
        assert!(!has("open the paypal tab", "pay"));
        assert!(!has("display settings", "pay"));
        assert!(!has("reorder", "order"));
        assert!(!has("uninstall it", "install"));
        assert!(has("empty the trash now", "empty the trash"));
    }

    #[test]
    fn amounts_and_programs() {
        assert!(has_amount("send £50 to bob"));
        assert!(has_amount("transfer $200"));
        assert!(!has_amount("costs £ a lot"));
        assert!(names_program("open anydesksetup.exe"));
        assert!(names_program("open the \"setup.msi\" file."));
        assert!(!names_program("open .exe"));
        assert!(!names_program("download the pdf"));
    }
}
