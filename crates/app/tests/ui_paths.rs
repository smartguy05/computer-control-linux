//! The UI message and peek types live in cc-assistant; cc-ui re-exports them at
//! their old paths, so the GTK panel and every `cc_ui::{UiEvent, …}` import
//! name the very same types.

use std::any::TypeId;

fn same<A: 'static, B: 'static>() -> bool {
    TypeId::of::<A>() == TypeId::of::<B>()
}

#[test]
fn old_cc_ui_paths_are_the_assistant_types() {
    assert!(same::<cc_ui::UiEvent, cc_assistant::UiEvent>());
    assert!(same::<cc_ui::UiCommand, cc_assistant::UiCommand>());
    assert!(same::<cc_ui::VoiceState, cc_assistant::VoiceState>());
    assert!(same::<cc_ui::ConfirmId, cc_assistant::ConfirmId>());
    assert!(same::<cc_ui::PeekFrame, cc_assistant::PeekFrame>());
    assert!(same::<cc_ui::PeekInput, cc_assistant::PeekInput>());
    assert!(same::<cc_ui::PeekControl, cc_assistant::PeekControl>());
    assert!(same::<cc_ui::PeekLink, cc_assistant::PeekLink>());
}

#[test]
fn old_cc_ui_peek_module_paths_still_resolve() {
    assert!(same::<cc_ui::peek::PeekFrame, cc_assistant::peek::PeekFrame>());
    assert!(same::<cc_ui::peek::PeekInput, cc_assistant::peek::PeekInput>());
    assert!(same::<
        cc_ui::peek::PeekControl,
        cc_assistant::peek::PeekControl,
    >());
    assert!(same::<cc_ui::peek::PeekLink, cc_assistant::peek::PeekLink>());
    // The view's pure geometry stays with the GTK window.
    assert_eq!(
        cc_ui::peek::to_frame(50.0, 50.0, (100.0, 100.0), (10.0, 10.0)),
        Some((0.5, 0.5))
    );
}
