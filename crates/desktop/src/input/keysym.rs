//! X11 keysyms for the RemoteDesktop portal's `NotifyKeyboardKeysym`.
//! Mutter maps keysyms to keycodes (and adds Shift when the keymap needs it).

use cc_core::action::keys::{Key, Modifier};

pub fn modifier(m: Modifier) -> i32 {
    match m {
        Modifier::Ctrl => 0xffe3,  // Control_L
        Modifier::Alt => 0xffe9,   // Alt_L
        Modifier::Shift => 0xffe1, // Shift_L
        Modifier::Super => 0xffeb, // Super_L
    }
}

pub fn key(k: Key) -> i32 {
    match k {
        Key::Return => 0xff0d,
        Key::Tab => 0xff09,
        Key::Escape => 0xff1b,
        Key::Backspace => 0xff08,
        Key::Delete => 0xffff,
        Key::Space => 0x20,
        Key::Left => 0xff51,
        Key::Up => 0xff52,
        Key::Right => 0xff53,
        Key::Down => 0xff54,
        Key::Home => 0xff50,
        Key::End => 0xff57,
        Key::PageUp => 0xff55,
        Key::PageDown => 0xff56,
        Key::Insert => 0xff63,
        Key::F(n) => 0xffbe + i32::from(n) - 1,
        Key::Char(c) => char_keysym(c),
    }
}

/// Keysym for a typed character: Latin-1 maps directly, other Unicode uses `0x0100_0000 + codepoint`.
pub fn char_keysym(c: char) -> i32 {
    match c {
        '\n' => 0xff0d,
        '\t' => 0xff09,
        c if (c as u32) < 0x100 => c as i32,
        c => 0x0100_0000 + c as i32,
    }
}

/// Linux evdev button codes for `NotifyPointerButton`.
pub fn button(b: cc_core::action::Button) -> i32 {
    match b {
        cc_core::action::Button::Left => 0x110,
        cc_core::action::Button::Right => 0x111,
        cc_core::action::Button::Middle => 0x112,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keysyms() {
        assert_eq!(key(Key::F(1)), 0xffbe);
        assert_eq!(key(Key::F(12)), 0xffc9);
        assert_eq!(char_keysym('a'), 0x61);
        assert_eq!(char_keysym('é'), 0xe9);
        assert_eq!(char_keysym('€'), 0x0100_20ac);
    }
}
