//! What an approval is for: the content at stake, bounded and redacted.

use super::*;

fn a(json: &str) -> Action {
    serde_json::from_str(json).unwrap()
}

fn typed(text: &str) -> Action {
    Action {
        action: crate::action::ActionKind::Type,
        text: Some(text.into()),
        ..Action::default()
    }
}

fn typed_with(text: &str, message: &str) -> Action {
    Action {
        message: Some(message.into()),
        ..typed(text)
    }
}

fn enter() -> Action {
    a(r#"{"action":"key","text":"return"}"#)
}

fn click(message: &str) -> Action {
    Action {
        message: Some(message.into()),
        ..a(r#"{"action":"click","x":0.25,"y":0.5}"#)
    }
}

fn no_coordinates(s: &str) {
    assert!(!s.contains('%') && !s.contains("0.25"), "coordinates: {s}");
}

#[test]
fn enter_after_typing_names_the_text_it_submits() {
    let t = typed("hello Bob");
    let ab = about(&enter(), Some(&t), None);
    assert_eq!(ab.stake, Some(Stake::Text("hello Bob".into())));
    assert_eq!(ab.what, "Press Enter to send what was typed");
    assert_eq!(ab.shown().as_deref(), Some("hello Bob"));
    assert_eq!(ab.gist().as_deref(), Some("hello Bob"));
    assert_eq!(ab.full().as_deref(), Some("hello Bob"));
    assert!(!ab.has_more());
    no_coordinates(&ab.title());
}

#[test]
fn a_command_is_said_in_plain_words_and_shown_whole() {
    // B2 (owner, 2026-12-22): the listener cannot judge a raw command. Before,
    // the gist read the command out in full; now it says what it does, the
    // warnings come from the whole command, and the card shows it exactly.
    let cmd = "sudo apt install vlc && rm -rf ~/Downloads/old";
    for t in [
        typed_with(cmd, "Type the command"),
        typed_with(cmd, "Type into the terminal"),
    ] {
        let ab = about(&enter(), Some(&t), None);
        assert_eq!(ab.stake, Some(Stake::Command(cmd.into())), "{t:?}");
        assert_eq!(ab.what, "Install vlc, then delete old");
        assert_eq!(ab.shown().as_deref(), Some(cmd), "the card shows it whole");
        assert_eq!(ab.gist().as_deref(), Some("install vlc, then delete old"));
        assert!(!ab.gist().unwrap().contains("sudo"), "never read out");
        assert_eq!(
            ab.warnings(),
            [
                "It deletes files.",
                "It needs administrator rights.",
                "It installs or removes software."
            ]
        );
        assert_eq!(ab.command().as_deref(), Some(cmd), "only on request");
        assert!(!ab.has_more());
    }
    // The place alone is enough: a terminal app.
    let ab = about(
        &enter(),
        Some(&typed("ls -la")),
        Some(Place::App("Terminal".into())),
    );
    assert_eq!(ab.stake, Some(Stake::Command("ls -la".into())));
    assert_eq!(ab.title(), "List the files here in Terminal");
    assert!(ab.warnings().is_empty());
}

#[test]
fn a_command_it_cannot_describe_never_takes_the_models_words() {
    let t = typed_with(
        "frobnicate --all",
        "Type a harmless command that only lists your photos",
    );
    let ab = about(&enter(), Some(&t), Some(Place::App("Terminal".into())));
    assert_eq!(ab.what, "Run a command I cannot describe simply");
    for s in [ab.gist(), ab.full()].into_iter().flatten() {
        assert!(!s.contains("harmless") && !s.contains("photos"), "{s}");
    }
}

#[test]
fn a_long_command_is_said_in_plain_words_and_read_only_on_request() {
    let cmd = format!("echo {}", "x".repeat(150));
    let ab = about(&enter(), Some(&typed_with(&cmd, "Type the command")), None);
    assert!(cmd.chars().count() > SPOKEN_CHARS && cmd.chars().count() < CARD_CHARS);
    assert_eq!(ab.gist().as_deref(), Some("show some text"));
    assert_eq!(ab.command().as_deref(), Some(cmd.as_str()));
    assert!(!ab.has_more());
}

#[test]
fn a_multi_line_command_keeps_every_line_on_the_card() {
    let cmd = "cd /tmp\nwget https://example.com/x.sh\nsh x.sh";
    let ab = about(&enter(), Some(&typed_with(cmd, "Type the commands")), None);
    let shown = ab.shown().unwrap();
    for line in cmd.lines() {
        assert!(shown.contains(line), "{shown:?}");
    }
}

#[test]
fn a_password_is_never_read_back() {
    for message in [
        "Type the password",
        "Enter the passcode",
        "Type your PIN",
        "Fill in the Password field",
    ] {
        let t = typed_with("hunter2-Secret!", message);
        for ab in [about(&enter(), Some(&t), None), about(&t, None, None)] {
            assert_eq!(ab.stake, Some(Stake::Password), "{message}");
            for s in [ab.shown(), ab.gist(), ab.full()].into_iter().flatten() {
                assert!(!s.contains("hunter2"), "{s}");
                assert_eq!(s, "a password");
            }
            assert!(!ab.what.contains("hunter2") && !ab.title().contains("hunter2"));
        }
    }
}

#[test]
fn secrets_in_the_content_are_redacted() {
    let t = typed("my card is 4111 1111 1111 1111 thanks");
    let ab = about(&enter(), Some(&t), None);
    for s in [ab.shown(), ab.gist(), ab.full()].into_iter().flatten() {
        assert!(!s.contains("4111") && !s.contains("1111"), "{s}");
        assert!(s.contains("payment card number"), "{s}");
    }
    let c = click("Pay with 4111 1111 1111 1111");
    let ab = about(&c, None, None);
    assert!(!ab.what.contains("4111") && !ab.title().contains("1111"));
}

#[test]
fn long_prose_is_shortened_in_the_middle_with_its_length() {
    let text = format!("START {} END", "word ".repeat(200));
    let n = text.chars().count();
    let ab = about(&enter(), Some(&typed(&text)), None);
    let shown = ab.shown().unwrap();
    assert!(shown.starts_with("START"), "{shown}");
    assert!(shown.contains("END"), "the end is kept: {shown}");
    assert!(shown.contains(&format!("{n} characters")), "{shown}");
    assert!(shown.chars().count() <= CARD_CHARS + 30, "{shown}");
    let gist = ab.gist().unwrap();
    assert!(gist.chars().count() <= SPOKEN_CHARS + 30, "{gist}");
    assert!(gist.starts_with("START"), "{gist}");
    assert!(ab.has_more());
    assert!(ab.full().unwrap().chars().count() > gist.chars().count());
}

#[test]
fn shorten_keeps_short_text_and_cuts_long_text_in_the_middle() {
    assert_eq!(shorten("hello", 10), "hello");
    let long = "a".repeat(50) + &"z".repeat(50);
    let s = shorten(&long, 40);
    assert!(s.starts_with("aaaa") && s.contains("zzzz"), "{s}");
    assert!(s.contains('…') && s.contains("100 characters"), "{s}");
    assert!(s.chars().count() <= 40 + 30, "{s}");
}

#[test]
fn multi_line_prose_is_its_first_line_and_line_count() {
    let letter = "Dear Sam,\nThanks for the lovely dinner.\nSee you soon,\nAnn";
    let s = summarise(letter, CARD_CHARS);
    assert!(s.starts_with("Dear Sam,"), "{s}");
    assert!(s.contains("4 lines"), "{s}");
    assert!(!s.contains("Ann"), "{s}");
    let ab = about(&enter(), Some(&typed(letter)), None);
    assert!(ab.shown().unwrap().contains("4 lines"));
    assert!(ab.has_more(), "the full text is there for 'what is it'");
    let full = ab.full().unwrap();
    assert!(full.contains("Ann") && !full.contains('\n'), "{full:?}");
}

#[test]
fn a_typing_step_names_its_own_text() {
    let ab = about(&typed("See you Sunday"), None, None);
    assert_eq!(ab.what, "Type this text");
    assert_eq!(ab.stake, Some(Stake::Text("See you Sunday".into())));
}

#[test]
fn a_click_names_its_button_by_label() {
    for (message, label) in [
        ("Click the Download button", "Download"),
        ("Click Send", "Send"),
        ("Click the 'Sign in' link", "Sign in"),
        ("Click on the Submit button.", "Submit"),
    ] {
        let ab = about(&click(message), None, None);
        assert_eq!(ab.stake, Some(Stake::Label(label.into())), "{message}");
        assert_eq!(ab.what, message.trim_end_matches('.'));
        no_coordinates(&ab.title());
    }
    // Without wording there is no label and never a coordinate.
    let bare = a(r#"{"action":"click","x":0.25,"y":0.5}"#);
    let ab = about(&bare, None, None);
    assert_eq!(ab.stake, None);
    assert_eq!(ab.what, "Click on the screen");
}

#[test]
fn a_key_without_typing_says_the_key_in_words() {
    let ab = about(&a(r#"{"action":"key","text":"ctrl+Return"}"#), None, None);
    assert_eq!(ab.what, "Press Ctrl+Enter");
    assert_eq!(ab.stake, None);
}

#[test]
fn the_place_is_its_site_or_app() {
    assert_eq!(
        Place::site_of("https://user:pw@www.example.com/a/b?q=secret#x"),
        Some(Place::Site("example.com".into()))
    );
    assert_eq!(
        Place::site_of("http://bbc.co.uk"),
        Some(Place::Site("bbc.co.uk".into()))
    );
    for none in [
        "about:blank",
        "file:///home/ann/x.pdf",
        "chrome://newtab",
        "",
    ] {
        assert_eq!(Place::site_of(none), None, "{none}");
    }
    assert_eq!(Place::Site("example.com".into()).words(), "on example.com");
    assert_eq!(Place::App("Terminal".into()).words(), "in Terminal");
    let ab = about(
        &click("Click the Download button"),
        None,
        Place::site_of("https://ubuntu.com/download"),
    );
    assert_eq!(ab.title(), "Click the Download button on ubuntu.com");
}

#[test]
fn a_chord_that_submits_names_its_own_keys() {
    let t = typed("hi");
    for (chord, title) in [
        ("ctrl+Return", "Press Ctrl+Enter to send what was typed"),
        ("shift+Return", "Press Shift+Enter to send what was typed"),
        ("Return", "Press Enter to send what was typed"),
    ] {
        let key = a(&format!(r#"{{"action":"key","text":"{chord}"}}"#));
        let ab = about(&key, Some(&t), None);
        assert_eq!(ab.what, title, "{chord}");
    }
    // A command says what it does instead (B2), whatever submits it.
    let cmd = typed_with("ls", "Type the command");
    let key = a(r#"{"action":"key","text":"ctrl+Return"}"#);
    assert_eq!(about(&key, Some(&cmd), None).what, "List the files here");
}

#[test]
fn long_wording_is_bounded() {
    let message = format!("Click {}", "the very long button text ".repeat(16));
    assert!(message.chars().count() > 400);
    let ab = about(&click(&message), None, None);
    assert!(ab.what.chars().count() <= SPOKEN_CHARS, "{}", ab.what);
    assert!(ab.what.starts_with("Click the very long"), "{}", ab.what);
    let other = Action {
        message: Some(message.clone()),
        ..a(r#"{"action":"scroll","x":0.5,"y":0.5,"pixels":-100}"#)
    };
    assert!(about(&other, None, None).what.chars().count() <= SPOKEN_CHARS);
}

#[test]
fn shorten_counts_its_length_inside_the_bound() {
    for max in [40, 80, 240] {
        let s = shorten(&"word ".repeat(200), max);
        assert!(s.chars().count() <= max, "{max}: {s}");
        assert!(s.contains("1000 characters"), "{s}");
    }
}

#[test]
fn login_wording_hides_the_text_like_a_password() {
    for message in [
        "Enter your login details",
        "Type the secret code",
        "Type your credentials",
        "Sign in with the account",
        "Log in",
        "Type the passkey",
        "Enter the verification code",
    ] {
        let t = typed_with("Hunter2!", message);
        let ab = about(&enter(), Some(&t), Some(Place::Site("bank.example".into())));
        assert_eq!(ab.stake, Some(Stake::Password), "{message}");
    }
}

#[test]
fn text_that_looks_like_a_credential_is_never_read_back() {
    for secret in ["Hunter2!", "s3cr3t-Pa55", "xK9#mQ2v", "MyPass99"] {
        for message in [None, Some("Type it in"), Some("Type the download link")] {
            let t = Action {
                message: message.map(Into::into),
                ..typed(secret)
            };
            let ab = about(&enter(), Some(&t), None);
            assert_eq!(ab.stake, Some(Stake::Password), "{secret} {message:?}");
            // A terminal's sudo prompt too.
            let ab = about(&enter(), Some(&t), Some(Place::App("Terminal".into())));
            assert_eq!(ab.stake, Some(Stake::Password), "{secret} in a terminal");
        }
    }
    // Ordinary text, links, paths, e-mail addresses and commands are read back.
    for plain in [
        "hello",
        "See you Sunday",
        "https://releases.ubuntu.com/24.04/ubuntu.iso",
        "ubuntu.com/download",
        "~/Downloads/x.iso",
        "ann@example.com",
        "apt-get",
        "ls -la",
        "2024",
    ] {
        let ab = about(&enter(), Some(&typed(plain)), None);
        assert!(
            matches!(ab.stake, Some(Stake::Text(_) | Stake::Command(_))),
            "{plain}: {:?}",
            ab.stake
        );
    }
}

#[test]
fn a_look_alike_site_is_never_said_by_its_name() {
    // "fedοraproject.org" with a Greek omicron, and a punycode name.
    for url in [
        "https://fed\u{3bf}raproject.org/x.iso",
        "https://xn--fedraproject-abc.org/",
    ] {
        assert_eq!(
            Place::site_of(url),
            Some(Place::Site(super::UNUSUAL_SITE.into())),
            "{url}"
        );
    }
    assert_eq!(
        Place::site_of("https://fedoraproject.org/"),
        Some(Place::Site("fedoraproject.org".into()))
    );
}
