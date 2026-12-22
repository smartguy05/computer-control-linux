//! The screen-block classifier: the new variant, the two legacy Windows texts,
//! and everything that is not a block (hidden apps, ordinary capture errors,
//! the Windows desktop's other refusals).

use super::*;

/// The Windows desktop's lock refusal, word for word (desktop-win's `refusal.rs`).
const WIN_LOCKED: &str =
    "locked: the computer is locked, so ccwin cannot see or use the screen until it is unlocked";
/// The Windows desktop's secure-desktop refusal, word for word.
const WIN_SECURE: &str = "secure desktop: Windows is asking for permission. That needs a helper.";

const ALL: [ScreenBlock; 3] = [
    ScreenBlock::Locked,
    ScreenBlock::PermissionPrompt,
    ScreenBlock::Other,
];

#[test]
fn the_new_variant_is_a_block_of_its_reason() {
    for reason in ALL {
        let e = CoreError::screen_unavailable(reason, "the desktop's own words");
        assert_eq!(ScreenBlock::of_error(&e), Some(reason));
        assert_eq!(e.screen_block(), Some(reason));
        // AgentEvent::Error carries only the text: it must say the same.
        assert_eq!(ScreenBlock::in_message(&e.to_string()), Some(reason));
    }
}

#[test]
fn the_variant_reads_as_its_plain_reason_without_the_detail() {
    let e = CoreError::screen_unavailable(ScreenBlock::Locked, "WTS_SESSION_LOCK");
    assert_eq!(e.to_string(), "screen unavailable: the computer is locked");
    assert_eq!(ScreenBlock::Locked.to_string(), "the computer is locked");
}

#[test]
fn the_legacy_windows_texts_are_the_same_blocks() {
    let locked = CoreError::Desktop(WIN_LOCKED.into());
    let secure = CoreError::Desktop(WIN_SECURE.into());
    assert_eq!(ScreenBlock::of_error(&locked), Some(ScreenBlock::Locked));
    assert_eq!(
        ScreenBlock::of_error(&secure),
        Some(ScreenBlock::PermissionPrompt)
    );
    // As an AgentEvent::Error message ("desktop: locked: ...").
    assert_eq!(
        ScreenBlock::in_message(&locked.to_string()),
        Some(ScreenBlock::Locked)
    );
    assert_eq!(
        ScreenBlock::in_message(&secure.to_string()),
        Some(ScreenBlock::PermissionPrompt)
    );
    // The prefixes are the stable part, not the rest of the words.
    let short = CoreError::Desktop(format!("{LEGACY_LOCKED} locked"));
    assert_eq!(short.screen_block(), Some(ScreenBlock::Locked));
}

#[test]
fn hidden_apps_and_ordinary_errors_are_not_blocks() {
    let not = [
        CoreError::Hidden("Bank".into()),
        CoreError::Desktop("screencast: the PipeWire stream ended".into()),
        CoreError::Desktop("no screenshot: the portal was cancelled".into()),
        // The Windows desktop's other refusals keep their meaning.
        CoreError::Desktop("elevated window: Task Manager runs as administrator".into()),
        CoreError::Desktop("overlay: that is ccwin's own overlay".into()),
        CoreError::Desktop(
            "window list: the open windows cannot be read, so ccwin cannot tell where its input \
             would go"
                .into(),
        ),
        // The prefix only counts at the start of a desktop error.
        CoreError::Desktop("the file is locked: by another program".into()),
        CoreError::Model("locked: rate limit".into()),
        CoreError::tool("calculator", "secure desktop: no"),
        CoreError::Cancelled,
        CoreError::StepLimit(20),
    ];
    for e in &not {
        assert_eq!(ScreenBlock::of_error(e), None, "{e:?}");
        assert_eq!(ScreenBlock::in_message(&e.to_string()), None, "{e}");
    }
}

#[test]
fn words_for_the_model_and_for_the_user() {
    assert_eq!(
        ScreenBlock::Locked.note(),
        "The screen cannot be seen right now: the computer is locked."
    );
    assert_eq!(
        ScreenBlock::Locked.spoken(),
        "The computer is locked, so I can't see the screen. Unlock it and ask me again."
    );
    // SPEC §6.3's words for the secure desktop.
    assert_eq!(
        ScreenBlock::PermissionPrompt.spoken(),
        "Windows is asking for permission. That needs a helper."
    );
    for reason in ALL {
        let note = reason.note();
        assert!(
            note.starts_with("The screen cannot be seen right now: ") && note.ends_with('.'),
            "{note}"
        );
        assert!(note.contains(reason.plain()), "{note}");
        assert!(!reason.spoken().is_empty());
        // Plain words: no prefixes, codes or the desktop's detail.
        assert!(!reason.plain().contains(':'), "{}", reason.plain());
    }
}
