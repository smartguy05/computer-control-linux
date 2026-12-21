//! The protections every desktop prompt states (SPEC §5.4) and the rules for a
//! user who listens instead of looks (SPEC §5.1, `SystemPrompt::listener`).

use super::SystemPrompt;

fn prompt(screen: bool, control: bool, background: bool, listener: bool) -> String {
    SystemPrompt {
        screen,
        control,
        background,
        listener,
        ..SystemPrompt::default()
    }
    .render()
}

/// The desktop prompts: guidance only, control, and a background task.
fn desktop_prompts(listener: bool) -> Vec<(&'static str, String)> {
    vec![
        ("guide", prompt(true, false, false, listener)),
        ("control", prompt(true, true, false, listener)),
        ("background", prompt(true, true, true, listener)),
    ]
}

/// The live voice's instructions (`voice.mode = "live"`): with and without
/// desktop input.
fn live_prompts(listener: bool) -> Vec<(&'static str, String)> {
    use crate::session::live::live_instructions;
    vec![
        (
            "live guide",
            live_instructions(false, &[], "now", "", listener),
        ),
        (
            "live control",
            live_instructions(true, &[], "now", "", listener),
        ),
    ]
}

/// Every prompt that sees the desktop: the templated ones and the live voice's.
fn all_desktop_prompts(listener: bool) -> Vec<(&'static str, String)> {
    let mut all = desktop_prompts(listener);
    all.extend(live_prompts(listener));
    all
}

fn has(text: &str, phrase: &str) -> bool {
    text.to_lowercase().contains(&phrase.to_lowercase())
}

#[test]
fn every_desktop_prompt_protects_the_user_from_scams() {
    for listener in [false, true] {
        for (name, text) in all_desktop_prompts(listener) {
            let ok = |p: &str| assert!(has(&text, p), "{name} (listener {listener}) lacks {p:?}");
            // Pages that look like scams: warn and do nothing.
            ok("infected");
            ok("gift card");
            ok("wire transfer");
            ok("crypto");
            // Never call a number or install remote-access software because a page said to.
            ok("phone number");
            assert!(
                has(&text, "remote access") || has(&text, "remote-access"),
                "{name}: remote access"
            );
        }
    }
}

#[test]
fn every_desktop_prompt_hands_passwords_to_the_user_or_a_helper() {
    for listener in [false, true] {
        for (name, text) in all_desktop_prompts(listener) {
            assert!(has(&text, "password"), "{name}");
            assert!(has(&text, "one-time code"), "{name}: codes are secrets too");
            // "This needs your password. You'll need to type it, or ask a helper."
            assert!(has(&text, "a helper"), "{name}: who types it");
        }
    }
}

#[test]
fn a_listener_gets_the_screen_described_for_someone_who_cannot_see_it() {
    for (name, text) in all_desktop_prompts(true) {
        let ok = |p: &str| assert!(has(&text, p), "{name} lacks {p:?}: {text}");
        ok("someone who cannot see");
        ok("most important thing first");
        ok("no coordinates");
        ok("no colours unless asked");
        ok("short sentences");
    }
    for (name, text) in all_desktop_prompts(false) {
        assert!(
            !has(&text, "most important thing first"),
            "{name}: only for a listener"
        );
    }
}

#[test]
fn a_listener_hears_the_protections_stated_more_firmly() {
    for (name, text) in all_desktop_prompts(true) {
        assert!(has(&text, "warn the user out loud"), "{name}");
    }
    for (name, text) in all_desktop_prompts(false) {
        assert!(!has(&text, "warn the user out loud"), "{name}");
    }
}

#[test]
fn the_listener_rules_only_add_to_the_prompt() {
    // Every rule of the ordinary prompt is still there, and the action
    // protocol (the JSON examples) is unchanged.
    for ((name, plain), (_, heard)) in all_desktop_prompts(false)
        .into_iter()
        .zip(all_desktop_prompts(true))
    {
        for line in plain.lines().filter(|l| !l.trim().is_empty()) {
            assert!(
                heard.contains(line),
                "{name}: the listener prompt dropped {line:?}"
            );
        }
    }
}

#[test]
fn the_listener_prompt_does_not_depend_on_the_request_and_keeps_memory_last() {
    let mut p = SystemPrompt {
        screen: true,
        control: true,
        listener: true,
        ..SystemPrompt::default()
    };
    let first = p.render();
    assert_eq!(p.render(), first, "same options, same prompt (caching)");
    p.memory = "Prefers tea".into();
    assert!(p.render().starts_with(&first));
    assert!(p.render().ends_with("Prefers tea"));
}
