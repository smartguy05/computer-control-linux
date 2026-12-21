//! Whole-word matching and the word lists behind [`super::Danger`].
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

/// Buying something. "order" counts only as a verb ("place order", "order
/// it"), never as a noun ("sort order", "track your order"); plural nouns
/// ("purchases", "payments") name pages, not acts.
pub(super) const PURCHASE: &[&str] = &[
    "buy",
    "buying",
    "purchase",
    "purchasing",
    "checkout",
    "check out",
    "place order",
    "place an order",
    "place your order",
    "order now",
    "order it",
    "order this",
    "order one",
    "complete order",
    "complete your order",
    "submit order",
    "submit your order",
    "confirm order",
    "confirm your order",
    "donate",
    "donating",
    "donation",
    "subscribe",
    "subscribing",
    "place bid",
    "place a bid",
    "bid now",
    "add a tip",
    "add tip",
    "leave a tip",
    "free trial",
    "upgrade to",
    "upgrade now",
    "upgrade your plan",
    "renew",
    "book now",
    "reserve",
    "rent",
];

/// Paying for something.
pub(super) const PAYMENT: &[&str] = &["pay", "paying", "payment", "pay now", "make a payment"];

/// Verbs that move money when an amount or the word money goes with them.
pub(super) const MONEY_VERBS: &[&str] = &[
    "send",
    "sending",
    "transfer",
    "transferring",
    "wire",
    "wiring",
];

/// Verbs that move money on their own, unless the wording is about files.
pub(super) const TRANSFER: &[&str] = &["transfer", "transferring", "wire", "wiring"];

/// Things that are transferred without money moving.
pub(super) const NOT_MONEY: &[&str] = &[
    "file",
    "files",
    "photo",
    "photos",
    "picture",
    "pictures",
    "data",
    "folder",
    "contacts",
    "music",
    "videos",
    "video",
    "documents",
    "call",
    "phone",
];

/// Wording that goes on to the next screen, after an amount was typed.
pub(super) const MOVE_ON: &[&str] = &[
    "send", "transfer", "confirm", "continue", "next", "submit", "pay", "ok", "okay", "proceed",
];

/// Words that name money.
pub(super) const MONEY: &[&str] = &[
    "money", "funds", "cash", "pounds", "dollars", "euros", "quid", "bitcoin", "crypto",
];

/// Currency symbols that start an amount ("£42.50").
const CURRENCY: &[char] = &['£', '$', '€', '¥', '₹'];

/// An amount of money: a currency symbol right before a digit.
pub(super) fn has_amount(text: &str) -> bool {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if CURRENCY.contains(&c) && chars.peek().is_some_and(char::is_ascii_digit) {
            return true;
        }
    }
    false
}

/// Typed text that is only an amount of money: digits with an optional
/// currency symbol, thousands commas and decimals ("500", "£1,250.00").
pub(super) fn is_amount(typed: &str) -> bool {
    let t = typed.trim();
    let t = t.strip_prefix(CURRENCY).unwrap_or(t).trim_start();
    t.chars().next().is_some_and(|c| c.is_ascii_digit())
        && t.chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
}

/// Deleting more than one thing, or for good.
pub(super) const DELETE_VERBS: &[&str] = &["delete", "erase", "wipe"];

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
    "installer",
    // Windows SmartScreen and User Account Control.
    "run anyway",
    "allow this app",
    "make changes to your device",
    "downloaded file",
    "file you downloaded",
    "run the program",
    "run the downloaded",
    "downloaded program",
    "downloaded installer",
    "downloaded app",
    "downloaded application",
    "downloaded setup",
    "user account control",
];

/// File endings of programs and installers.
const PROGRAMS: &[&str] = &[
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
    "share screen with",
    "share your screen with",
    "share my screen with",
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
