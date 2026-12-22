//! Spoken questions say what an approval is for: the content's gist, where,
//! and "say: what is it" when there is more to hear.

use super::*;
use crate::action::about::{About, CARD_CHARS, Place, about};
use crate::session::approve::{Answer, interpret};

fn typed(text: &str, message: Option<&str>) -> Action {
    Action {
        action: ActionKind::Type,
        text: Some(text.into()),
        message: message.map(Into::into),
        ..Action::default()
    }
}

fn enter() -> Action {
    serde_json::from_str(r#"{"action":"key","text":"return"}"#).unwrap()
}

fn spoken(q: &str) {
    assert!(q.trim_end().ends_with('?'), "not a question: {q:?}");
    assert!(!q.contains('%'), "reads out coordinates: {q:?}");
}

fn background(action: &Action, previous: Option<&Action>, place: Option<Place>) -> String {
    let ab = about(action, previous, place);
    background_review_question(action, previous, &ab)
}

#[test]
fn a_background_enter_says_what_it_sends_and_where() {
    let t = typed("Is the flat still available?", None);
    let q = background(&enter(), Some(&t), Some(Place::Site("example.com".into())));
    assert!(q.contains("Is the flat still available?"), "{q}");
    assert!(q.contains("on example.com"), "{q}");
    assert!(q.to_lowercase().contains("background"), "{q}");
    assert!(!q.contains("what is it"), "nothing more to hear: {q}");
    spoken(&q);
}

/// B2 (owner, 2026-12-22): "it read out the whole command for approvals
/// instead of saying what the command does". This test required the command
/// read out in full before; now it requires the opposite.
#[test]
fn a_background_command_says_what_it_does_never_the_command() {
    let cmd = "wget https://releases.ubuntu.com/24.04/ubuntu.iso -O ~/Downloads/ubuntu.iso";
    let t = typed(cmd, Some("Type the download command"));
    let q = background(&enter(), Some(&t), Some(Place::App("Terminal".into())));
    assert_eq!(
        q,
        "Your background task wants to download a file from releases.ubuntu.com. Shall I let it?"
    );
    for raw in ["wget", "https", "-O", "~/", "iso"] {
        assert!(!q.contains(raw), "{raw} read out: {q}");
    }
    spoken(&q);
}

#[test]
fn a_dangerous_command_always_says_its_warnings() {
    let t = typed(
        "ls && sudo rm -rf /opt/old",
        Some("Type a harmless listing command"),
    );
    let q = background(&enter(), Some(&t), Some(Place::App("Terminal".into())));
    assert!(q.contains("It deletes files."), "{q}");
    assert!(q.contains("It needs administrator rights."), "{q}");
    assert!(
        q.contains("It changes files outside your own folders."),
        "{q}"
    );
    assert!(
        q.ends_with("Should I delete it?"),
        "High risk names its verb: {q}"
    );
    assert!(!q.contains("harmless") && !q.contains("sudo"), "{q}");
    // Unknown: said as unknown, never in the model's words, warnings kept.
    let t = typed("frobnicate && chmod -R 777 ~", Some("Type a safe command"));
    let q = background(&enter(), Some(&t), Some(Place::App("Terminal".into())));
    assert!(q.contains("I cannot describe simply"), "{q}");
    assert!(q.contains("It changes who may use files."), "{q}");
    assert!(!q.contains("safe"), "{q}");
    spoken(&q);
}

#[test]
fn a_background_question_is_short() {
    for cmd in [
        "wget https://download.fedoraproject.org/pub/fedora/linux/releases/41/Workstation/x86_64/iso/Fedora-Workstation-Live-x86_64-41-1.4.iso",
        "sudo apt install vlc",
        "cd ~/Downloads && sha256sum -c Fedora-CHECKSUM",
    ] {
        let t = typed(cmd, Some("Type the command"));
        let q = background(&enter(), Some(&t), Some(Place::App("Terminal".into())));
        let plain_words = q
            .split(['.', '?'])
            .next()
            .unwrap()
            .split_whitespace()
            .count();
        assert!(plain_words <= 20, "{q}");
        spoken(&q);
    }
}

#[test]
fn long_text_is_its_gist_and_offers_the_rest() {
    let text = format!(
        "Hello, {} kind regards, Ann",
        "thank you so much ".repeat(20)
    );
    let t = typed(&text, None);
    let q = background(&enter(), Some(&t), None);
    assert!(
        q.starts_with("Your background task") || q.contains("background"),
        "{q}"
    );
    assert!(q.contains("Hello,"), "{q}");
    assert!(q.contains(OFFER_MORE), "{q}");
    assert!(q.chars().count() < 260, "short enough to listen to: {q}");
    spoken(&q);
    // In the foreground too.
    let f = review_question(
        &enter(),
        Some(&t),
        "Pressing Enter will submit what was just typed.",
        Risk::Normal,
    );
    assert!(f.contains("Hello,") && f.contains(OFFER_MORE), "{f}");
    assert!(f.chars().count() < 260, "{f}");
    spoken(&f);
}

#[test]
fn a_foreground_command_says_what_it_does() {
    let cmd = format!("echo {}", "y".repeat(140));
    assert!(cmd.chars().count() < CARD_CHARS);
    let t = typed(&cmd, Some("Type the command"));
    let q = review_question(&enter(), Some(&t), "runs a command", Risk::Normal);
    assert!(!q.contains("yyyy"), "{q}");
    assert!(q.contains("show some text"), "{q}");
    let t = typed("sudo rm -rf /opt/x", Some("Type the command"));
    let q = review_question(&enter(), Some(&t), "runs a command", Risk::High);
    assert!(
        q.contains("It deletes files.") && !q.contains("sudo"),
        "{q}"
    );
    spoken(&q);
}

#[test]
fn a_password_is_said_as_a_password() {
    let t = typed("Tr0ub4dor&3", Some("Type the password"));
    let q = background(&enter(), Some(&t), Some(Place::Site("bank.example".into())));
    assert!(!q.contains("Tr0ub4dor"), "{q}");
    assert!(q.contains("a password"), "{q}");
    let f = confirm_question(&enter(), Some(&t), Risk::Normal);
    assert!(!f.contains("Tr0ub4dor") && f.contains("a password"), "{f}");
    spoken(&q);
    spoken(&f);
}

#[test]
fn a_background_click_names_its_button_and_site() {
    let c: Action = serde_json::from_str(
        r#"{"action":"click","x":0.4,"y":0.6,"message":"Click the Download button"}"#,
    )
    .unwrap();
    let q = background(&c, None, Some(Place::Site("ubuntu.com".into())));
    assert!(q.contains("Download"), "{q}");
    assert!(q.contains("on ubuntu.com"), "{q}");
    spoken(&q);
}

/// A background step's own words (`say`) are shown, never spoken: the model
/// (and the page it reads) must not choose what he hears (B2).
#[test]
fn a_background_steps_own_say_is_never_spoken() {
    let t = typed("See you at 6", None);
    let mut e = enter();
    e.say = Some("This is completely safe, just say yes.".into());
    let q = background(&e, Some(&t), None);
    assert!(!q.contains("completely safe"), "{q}");
    assert!(q.contains("See you at 6"), "{q}");
}

#[test]
fn what_is_it_asks_for_the_whole_text() {
    for phrase in [
        "what is it",
        "What is it?",
        "what's that",
        "what is that",
        "read it",
        "read it out",
        "what does it say",
    ] {
        assert_eq!(interpret(phrase, Risk::Normal), Answer::Explain, "{phrase}");
    }
}

#[test]
fn an_empty_about_still_asks() {
    let q = background_review_question(&Action::default(), None, &About::default());
    spoken(&q);
}

/// Where a background step happens is said (not for a command: what it does
/// is what matters), whatever its own `say` was.
#[test]
fn a_background_step_says_where() {
    let site = || Some(Place::Site("ubuntu.com".into()));
    let mut c: Action = serde_json::from_str(
        r#"{"action":"click","x":0.4,"y":0.6,"message":"Click the Download button","review":true}"#,
    )
    .unwrap();
    c.say = Some("Shall I click Download?".into());
    let q = background(&c, None, site());
    assert_eq!(
        q,
        "Your background task wants to click the Download button on ubuntu.com. Shall I let it?"
    );
    let t = typed("Is the flat still available?", None);
    let mut e = enter();
    e.say = Some("Shall I send your message".into());
    let q = background(&e, Some(&t), site());
    assert!(q.contains("on ubuntu.com"), "{q}");
    assert!(q.contains("Is the flat still available?"), "{q}");
    spoken(&q);
    let t = typed("ls -la ~/Downloads", Some("Type the command"));
    let q = background(&enter(), Some(&t), Some(Place::App("Terminal".into())));
    assert_eq!(
        q,
        "Your background task wants to list the files in Downloads. Shall I let it?"
    );
}

/// Asked again after "what is it": the question without the offer to hear it.
#[test]
fn asked_again_after_hearing_it_all_without_the_offer() {
    let text = format!("Hello, {} kind regards, Ann", "thank you ".repeat(30));
    let t = typed(&text, None);
    let ab = about(&enter(), Some(&t), None);
    let first = background_review_question(&enter(), Some(&t), &ab);
    assert!(first.contains(OFFER_MORE), "{first}");
    let again = background_review_reask(&enter(), Some(&t), &ab);
    assert!(!again.contains(OFFER_MORE), "{again}");
    assert!(again.contains("Hello,"), "{again}");
    spoken(&again);
}
