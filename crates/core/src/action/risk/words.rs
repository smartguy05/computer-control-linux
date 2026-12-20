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

/// Buying something.
pub(super) const PURCHASE: &[&str] = &[
    "buy",
    "buying",
    "purchase",
    "purchases",
    "purchasing",
    "checkout",
    "order",
];

/// Paying for something.
pub(super) const PAYMENT: &[&str] = &["pay", "paying", "payment", "payments", "pay now"];

/// Verbs that move money when an amount or the word money goes with them.
pub(super) const MONEY_VERBS: &[&str] = &[
    "send",
    "sending",
    "transfer",
    "transferring",
    "wire",
    "wiring",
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

/// Deleting more than one thing, or for good.
pub(super) const DELETE_VERBS: &[&str] = &["delete", "erase", "wipe"];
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
];

/// Installing or running a program.
pub(super) const SOFTWARE: &[&str] = &["install", "installs", "installing", "installer"];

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
