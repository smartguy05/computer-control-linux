//! Input injection helpers, shared by the portal session (the user's desktop) and
//! the back desk (Mutter's own RemoteDesktop API).

pub mod keysym;

// Moved to cc-capture; kept here at the old path.
pub use cc_capture::entry;

use cc_core::Result;
use cc_core::action::keys::Chord;

/// Something that can press and release a keysym.
pub trait Keys {
    fn keysym(&self, sym: i32, pressed: bool) -> impl Future<Output = Result<()>> + Send;
}

/// Press modifiers, tap the key, release in reverse order.
pub async fn chord(k: &(impl Keys + Sync), chord: &Chord) -> Result<()> {
    let mods: Vec<i32> = chord
        .modifiers
        .iter()
        .map(|m| keysym::modifier(*m))
        .collect();
    for m in &mods {
        k.keysym(*m, true).await?;
    }
    let tapped = match chord.key {
        Some(key) => {
            let sym = keysym::key(key);
            let down = k.keysym(sym, true).await;
            let up = k.keysym(sym, false).await;
            down.and(up)
        }
        None => Ok(()),
    };
    for m in mods.iter().rev() {
        k.keysym(*m, false).await?;
    }
    tapped
}

/// Type `text` one character at a time.
pub async fn type_text(k: &(impl Keys + Sync), text: &str) -> Result<()> {
    for c in text.chars() {
        let sym = keysym::char_keysym(c);
        k.keysym(sym, true).await?;
        k.keysym(sym, false).await?;
        tokio::time::sleep(std::time::Duration::from_millis(8)).await;
    }
    Ok(())
}

/// Type `text` line by line, with Shift+Enter between lines, so a chat box or a
/// form is not submitted halfway (used where the clipboard is not available).
pub async fn type_lines(k: &(impl Keys + Sync), text: &str) -> Result<()> {
    let newline = cc_core::action::keys::parse_chord("shift+return").expect("a valid chord");
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            chord(k, &newline).await?;
        }
        type_text(k, line).await?;
    }
    Ok(())
}

/// Enter `text` without the clipboard: line by line when it has line breaks.
pub async fn enter_without_clipboard(k: &(impl Keys + Sync), text: &str) -> Result<()> {
    let text = entry::normalize(text);
    match entry::plan_entry(&text, false) {
        entry::Entry::Lines => type_lines(k, &text).await,
        _ => type_text(k, &text).await,
    }
}

/// Wheel steps for a scroll of `pixels` (positive scrolls up, ≈ 100 px per step).
pub fn scroll_steps(pixels: i32) -> i32 {
    -(pixels.signum() * ((pixels.abs() + 50) / 100).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::action::keys::parse_chord;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Log(Mutex<Vec<(i32, bool)>>);
    impl Keys for Log {
        async fn keysym(&self, sym: i32, pressed: bool) -> Result<()> {
            self.0.lock().unwrap().push((sym, pressed));
            Ok(())
        }
    }

    #[tokio::test]
    async fn chord_releases_in_reverse() {
        let log = Log::default();
        chord(&log, &parse_chord("ctrl+shift+t").unwrap())
            .await
            .unwrap();
        let ev = log.0.lock().unwrap().clone();
        assert_eq!(ev.len(), 6);
        assert!(ev[..3].iter().all(|(_, p)| *p));
        assert_eq!(ev[0].0, ev[5].0);
        assert_eq!(ev[1].0, ev[4].0);
    }

    #[tokio::test]
    async fn types_each_char() {
        let log = Log::default();
        type_text(&log, "ab").await.unwrap();
        assert_eq!(log.0.lock().unwrap().len(), 4);
    }

    #[tokio::test]
    async fn lines_are_joined_with_shift_enter() {
        let log = Log::default();
        enter_without_clipboard(&log, "a\r\nb").await.unwrap();
        let ev = log.0.lock().unwrap().clone();
        let ret = keysym::char_keysym('\n');
        // a, shift down, return down/up, shift up, b: no bare Return.
        assert_eq!(ev.len(), 2 + 4 + 2);
        assert_eq!(ev.iter().filter(|(s, p)| *s == ret && *p).count(), 1);
        assert_eq!(
            ev[2],
            (
                keysym::modifier(cc_core::action::keys::Modifier::Shift),
                true
            )
        );
    }

    #[test]
    fn scroll_rounds_to_steps() {
        assert_eq!(scroll_steps(100), -1);
        assert_eq!(scroll_steps(-250), 3);
        assert_eq!(scroll_steps(10), -1);
    }
}
