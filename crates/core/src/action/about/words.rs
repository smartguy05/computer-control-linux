//! What a step's own wording says about its content: a click's button by its
//! label, a password field, a command, a terminal app.

use super::Place;
use crate::action::Action;

/// The longest label taken from a click's wording; longer is a sentence.
const MAX_LABEL_WORDS: usize = 6;

/// The step's wording, lower-cased, as words (its `message` and `say`).
fn wording(action: &Action) -> Vec<String> {
    [&action.message, &action.say]
        .into_iter()
        .flatten()
        .flat_map(|t| {
            t.split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(str::to_lowercase)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The type step's wording names a password field or a sign-in: "password",
/// "passcode", "passphrase", "PIN", "passkey", "credentials", "login", "log
/// in", "sign in", "secret", "code" (a verification code). Wide on purpose: a
/// wrong guess only hides text, a missed one reads a secret aloud.
pub(super) fn names_password(action: &Action) -> bool {
    let words = wording(action);
    let one = words.iter().any(|w| {
        matches!(
            w.as_str(),
            "password"
                | "passwords"
                | "passcode"
                | "passphrase"
                | "passkey"
                | "pin"
                | "credential"
                | "credentials"
                | "login"
                | "logon"
                | "signin"
                | "secret"
                | "code"
                | "otp"
                | "2fa"
        )
    });
    let pair = words
        .windows(2)
        .any(|p| matches!(p[1].as_str(), "in" | "on") && matches!(p[0].as_str(), "log" | "sign"));
    one || pair
}

/// `text` looks like a credential, whatever the step's wording says: one
/// token of 6 to 64 characters, not a link, path or e-mail address, mixing at
/// least three of lower case, upper case, digits and symbols ("Hunter2!",
/// "s3cr3t-Pa55"). A heuristic: the back desk does not report the focused
/// field's role (a password field), so text that looks like one is never read
/// back.
pub(super) fn looks_like_secret(text: &str) -> bool {
    let t = text.trim();
    let n = t.chars().count();
    if !(6..=64).contains(&n)
        || t.chars().any(char::is_whitespace)
        || t.contains("://")
        || t.contains(['/', '@'])
        || t.starts_with(['~', '.'])
    {
        return false;
    }
    let classes = [
        t.chars().any(|c| c.is_lowercase()),
        t.chars().any(|c| c.is_uppercase()),
        t.chars().any(|c| c.is_ascii_digit()),
        t.chars()
            .any(|c| !c.is_alphanumeric() && !matches!(c, '-' | '_' | '.')),
    ];
    classes.iter().filter(|&&c| c).count() >= 3
}

/// The type step's wording names a command or a terminal.
pub(super) fn names_command(action: &Action) -> bool {
    wording(action)
        .iter()
        .any(|w| matches!(w.as_str(), "command" | "commands" | "terminal" | "shell"))
}

/// `place` is a terminal app ("Terminal", "Konsole", "Windows PowerShell").
pub(super) fn is_terminal(place: Option<&Place>) -> bool {
    let Some(Place::App(name)) = place else {
        return false;
    };
    let name = name.to_lowercase();
    [
        "terminal",
        "console",
        "konsole",
        "xterm",
        "powershell",
        "command prompt",
        "ptyxis",
        "tilix",
        "alacritty",
        "kitty",
        "wezterm",
    ]
    .iter()
    .any(|t| name.contains(t))
}

/// The button or link a click's wording names: "Download" of "Click the
/// Download button", "Sign in" of "Click the 'Sign in' link". `None` when the
/// wording does not start with a click or names nothing short enough.
pub(super) fn label_of(message: &str) -> Option<String> {
    let m = message.trim().trim_end_matches(['.', '!']);
    let lower = m.to_lowercase();
    let rest_at = [
        "double-click on the ",
        "double-click the ",
        "double-click on ",
        "double-click ",
        "click on the ",
        "click the ",
        "click on ",
        "click ",
        "press the ",
        "tap on the ",
        "tap the ",
        "tap ",
    ]
    .iter()
    .find(|p| lower.starts_with(*p))
    .map(|p| p.len())?;
    // `get`: a case mapping that changes a length never splits a character.
    let mut rest = m.get(rest_at..)?.trim();
    for suffix in [" button", " link", " tab", " icon", " menu item", " option"] {
        if rest.to_lowercase().ends_with(suffix)
            && let Some(cut) = rest.get(..rest.len().saturating_sub(suffix.len()))
        {
            rest = cut.trim_end();
            break;
        }
    }
    let quotes: &[char] = &['\'', '"', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}'];
    let label = rest.trim_matches(quotes).trim();
    let words = label.split_whitespace().count();
    (words > 0 && words <= MAX_LABEL_WORDS).then(|| label.to_string())
}
