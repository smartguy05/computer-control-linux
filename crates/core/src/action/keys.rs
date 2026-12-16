//! Key chords such as `return`, `ctrl+l`, `ctrl+shift+t`, `super`.
//!
//! The model writes chords as `+`-separated, case-insensitive names. The desktop
//! crate maps [`Key`] to X keysyms for the RemoteDesktop portal.

/// A modifier held while the main key is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Super,
}

/// A non-modifier key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Return,
    Tab,
    Escape,
    Backspace,
    Delete,
    Space,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    /// F1..=F12
    F(u8),
    /// A printable ASCII character (letters are lowercase).
    Char(char),
}

/// A parsed chord: modifiers plus an optional main key (`super` alone has none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub modifiers: Vec<Modifier>,
    pub key: Option<Key>,
}

fn modifier(name: &str) -> Option<Modifier> {
    Some(match name {
        "ctrl" | "control" => Modifier::Ctrl,
        "alt" | "option" => Modifier::Alt,
        "shift" => Modifier::Shift,
        "super" | "meta" | "win" | "cmd" => Modifier::Super,
        _ => return None,
    })
}

fn key(name: &str) -> Option<Key> {
    Some(match name {
        "return" | "enter" => Key::Return,
        "tab" => Key::Tab,
        "escape" | "esc" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "space" => Key::Space,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" | "page_up" => Key::PageUp,
        "pagedown" | "page_down" => Key::PageDown,
        "insert" => Key::Insert,
        "plus" => Key::Char('+'),
        f if f.len() >= 2 && f.starts_with('f') => {
            let n: u8 = f[1..].parse().ok()?;
            if (1..=12).contains(&n) {
                Key::F(n)
            } else {
                return None;
            }
        }
        c if c.chars().count() == 1 => {
            let ch = c.chars().next()?;
            if ch.is_ascii_graphic() {
                Key::Char(ch.to_ascii_lowercase())
            } else {
                return None;
            }
        }
        _ => return None,
    })
}

/// Parse a chord like `ctrl+shift+t`. Errors explain what was wrong.
pub fn parse_chord(text: &str) -> Result<Chord, String> {
    let lower = text.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return Err("empty key".into());
    }
    let parts: Vec<&str> = if lower == "+" {
        vec!["+"]
    } else {
        lower.split('+').map(str::trim).collect()
    };
    let mut chord = Chord {
        modifiers: Vec::new(),
        key: None,
    };
    for (i, part) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        if let Some(m) = modifier(part) {
            if !chord.modifiers.contains(&m) {
                chord.modifiers.push(m);
            }
        } else if last {
            chord.key = Some(key(part).ok_or_else(|| format!("unknown key `{part}`"))?);
        } else {
            return Err(format!("`{part}` is not a modifier"));
        }
    }
    if chord.key.is_none() && chord.modifiers.len() != 1 {
        return Err("a chord needs a main key".into());
    }
    chord.modifiers.sort();
    Ok(chord)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chords() {
        let c = parse_chord("Ctrl+Shift+T").unwrap();
        assert_eq!(c.modifiers, vec![Modifier::Ctrl, Modifier::Shift]);
        assert_eq!(c.key, Some(Key::Char('t')));
        assert_eq!(parse_chord("enter").unwrap().key, Some(Key::Return));
        assert_eq!(parse_chord("f5").unwrap().key, Some(Key::F(5)));
        assert_eq!(
            parse_chord("super").unwrap().modifiers,
            vec![Modifier::Super]
        );
        assert_eq!(parse_chord("+").unwrap().key, Some(Key::Char('+')));
    }

    #[test]
    fn rejects_bad_chords() {
        assert!(parse_chord("").is_err());
        assert!(parse_chord("ctrl+nope").is_err());
        assert!(parse_chord("a+b").is_err());
        assert!(parse_chord("f13").is_err());
        assert!(parse_chord("ctrl+shift").is_err());
    }
}
