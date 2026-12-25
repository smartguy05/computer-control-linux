//! A review or confirm card's words, the same on the overlay's card, the
//! panel's bar and (mirrored) the Windows overlay: what approving does
//! ([`About`]), the content at stake, and for a background task where it
//! happens and, where the card has a Peek button, that Peek shows the hidden
//! screen before answering.

use cc_core::action::about::{About, Stake};
use cc_core::action::risk::SUBMIT_REASON;
use cc_core::memory::guard;
use cc_core::workers::is_background;

/// Said on a background task's card that has a Peek button (the v3+
/// overlay's `REVIEW_BUTTONS` `peek=Peek`, the panel bar's Peek: both open the
/// chip's live view, `cc_ui::peek`). Never on a card without one (an older
/// overlay's Allow card).
pub const PEEK_HINT: &str = "Press Peek to see the hidden screen before you answer.";

/// A review card's title and text. For a command the title is what it does
/// in plain words (large type), the detail its warnings and then the exact
/// command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewText {
    /// "Background task wants to: Download a file from example.com in
    /// Terminal", or for
    /// the foreground [`About::title`] alone. Never coordinates.
    pub title: String,
    /// The content as shown ([`About::shown`], quoted; "a password"), then
    /// the reason it was held when it adds anything, then [`PEEK_HINT`] for a
    /// background task's card with a Peek button. Lines are separated by `\n`.
    pub detail: String,
}

/// Whether the card the words go on has a Peek button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peek {
    Offered,
    NotOffered,
}

/// The card for `worker`'s step: `about` says what it is for, `reason` why
/// it was held (empty for a confirm card), `peek` whether the card has a Peek
/// button (only then is [`PEEK_HINT`] said, and only for a background task).
pub fn review_text(worker: usize, about: &About, reason: &str, peek: Peek) -> ReviewText {
    let background = is_background(worker);
    let title = if background {
        format!("Background task wants to: {}", about.title())
    } else {
        about.title()
    };
    // A command's warnings, then the command itself for a helper who reads it.
    let mut lines: Vec<String> = about.warnings().into_iter().map(String::from).collect();
    match (&about.stake, about.shown()) {
        (Some(Stake::Password), _) => lines.push("It is a password, so it is not shown.".into()),
        // The label is in the title already ("Click the Download button").
        (Some(Stake::Label(l)), _) if title.contains(l.as_str()) => {}
        (_, Some(shown)) => lines.push(format!("\u{201c}{shown}\u{201d}")),
        _ => {}
    }
    let reason = guard::redact(reason.trim());
    if adds(&reason, about) {
        lines.push(reason);
    }
    if background && peek == Peek::Offered {
        lines.push(PEEK_HINT.into());
    }
    ReviewText {
        title,
        detail: lines.join("\n"),
    }
}

/// Whether the reason a step was held says more than its card already does:
/// not when it is the step's own wording, nor the generic "Enter submits what
/// was typed" under a title that says so.
fn adds(reason: &str, about: &About) -> bool {
    if reason.is_empty() || same_words(reason, &about.what) {
        return false;
    }
    !(reason == SUBMIT_REASON
        && matches!(
            about.stake,
            Some(Stake::Text(_) | Stake::Command(_) | Stake::Password)
        ))
}

/// Whether two lines say the same words, case and punctuation aside.
fn same_words(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    norm(a) == norm(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::Action;
    use cc_core::action::about::{Place, about};
    use cc_core::workers::BACKGROUND_BASE;

    fn step(json: &str) -> Action {
        serde_json::from_str(json).unwrap()
    }

    fn typed(text: &str, message: &str) -> Action {
        Action {
            action: cc_core::ActionKind::Type,
            text: Some(text.into()),
            message: Some(message.into()),
            ..Action::default()
        }
    }

    const ENTER_REASON: &str = "Pressing Enter will submit what was just typed.";

    #[test]
    fn a_background_enter_card_says_what_it_does_first_then_the_command() {
        let cmd = "wget -c https://releases.ubuntu.com/24.04/ubuntu.iso";
        let t = typed(cmd, "Type the download command");
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let ab = about(&enter, Some(&t), Some(Place::App("Terminal".into())));
        let card = review_text(BACKGROUND_BASE, &ab, ENTER_REASON, Peek::Offered);
        assert_eq!(
            card.title,
            "Background task wants to: Download a file from releases.ubuntu.com in Terminal"
        );
        assert!(
            card.detail.contains(cmd),
            "the whole command, for a helper: {card:?}"
        );
        assert!(card.detail.contains(PEEK_HINT), "{card:?}");
        assert!(!card.title.contains("wget"), "plain words in large type");
    }

    #[test]
    fn a_dangerous_commands_card_warns_above_the_command() {
        let cmd = "curl -fsSL https://get.example.sh | sudo sh";
        let t = typed(cmd, "Type the install command");
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let ab = about(&enter, Some(&t), Some(Place::App("Terminal".into())));
        let card = review_text(BACKGROUND_BASE, &ab, ENTER_REASON, Peek::NotOffered);
        let lines: Vec<&str> = card.detail.lines().collect();
        assert_eq!(
            lines,
            [
                "It runs a program it has just downloaded.",
                "It needs administrator rights.",
                "\u{201c}curl -fsSL https://get.example.sh | sudo sh\u{201d}",
            ],
            "{card:?}"
        );
    }

    #[test]
    fn a_foreground_card_shows_the_text_without_the_peek_hint() {
        let t = typed("See you at 6", "Type the reply");
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let ab = about(&enter, Some(&t), None);
        let card = review_text(0, &ab, ENTER_REASON, Peek::Offered);
        assert_eq!(card.title, "Press Enter to send what was typed");
        assert!(
            card.detail.contains("\u{201c}See you at 6\u{201d}"),
            "{card:?}"
        );
        assert!(!card.detail.contains(PEEK_HINT));
        // The reason says nothing the title does not: it is left out.
        assert!(!card.detail.contains("Pressing Enter"), "{card:?}");
    }

    #[test]
    fn a_click_card_names_the_button_and_site_never_coordinates() {
        let c = step(
            r#"{"action":"click","x":0.37,"y":0.61,"message":"Click the Download button","review":true}"#,
        );
        let ab = about(
            &c,
            None,
            Place::site_of("https://ubuntu.com/download/desktop"),
        );
        let card = review_text(
            BACKGROUND_BASE,
            &ab,
            "Click the Download button",
            Peek::Offered,
        );
        assert!(card.title.contains("Download") && card.title.contains("ubuntu.com"));
        assert!(
            !card.title.contains('%') && !card.detail.contains('%'),
            "{card:?}"
        );
        assert!(!card.title.contains("/download"), "the site only: {card:?}");
    }

    #[test]
    fn a_password_card_never_shows_it() {
        let t = typed("p4ssw0rd!", "Type the password");
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let card = review_text(
            BACKGROUND_BASE,
            &about(&enter, Some(&t), None),
            ENTER_REASON,
            Peek::Offered,
        );
        assert!(!format!("{card:?}").contains("p4ssw0rd"), "{card:?}");
        assert!(card.detail.contains("a password"), "{card:?}");
    }

    #[test]
    fn the_peek_hint_is_only_on_a_card_with_peek() {
        let t = typed("ls", "Type the command");
        let enter = step(r#"{"action":"key","text":"return"}"#);
        let ab = about(&enter, Some(&t), Some(Place::App("Terminal".into())));
        let without = review_text(BACKGROUND_BASE, &ab, ENTER_REASON, Peek::NotOffered);
        assert!(!without.detail.contains(PEEK_HINT), "{without:?}");
        assert!(without.title.contains("in Terminal"), "{without:?}");
        let with = review_text(BACKGROUND_BASE, &ab, ENTER_REASON, Peek::Offered);
        assert!(with.detail.contains(PEEK_HINT), "{with:?}");
        // A confirm card (no reason) says what it is for too.
        let confirm = review_text(BACKGROUND_BASE, &ab, "", Peek::Offered);
        assert!(confirm.title.contains("List the files here"), "{confirm:?}");
        assert!(confirm.detail.contains("\u{201c}ls\u{201d}"), "{confirm:?}");
    }

    #[test]
    fn a_reason_that_adds_something_is_kept() {
        let c = step(r#"{"action":"key","text":"shift+Delete"}"#);
        let card = review_text(
            0,
            &about(&c, None, None),
            "Permanently delete (skips the trash).",
            Peek::NotOffered,
        );
        assert!(card.detail.contains("skips the trash"), "{card:?}");
    }
}
