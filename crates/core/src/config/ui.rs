//! `[ui]`: the tray, shortcuts, the big key and the overlay's look.

use serde::{Deserialize, Serialize};

/// Interface settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    /// Show the tray icon.
    pub tray: bool,
    /// Preferred global shortcut, in GTK accelerator syntax (the portal may let the user change it).
    pub hotkey: String,
    /// Where tools save files; empty = `~/Pictures/cclinux`.
    pub output_dir: String,
    /// Preferred stop shortcut, in GTK accelerator syntax; empty = the platform's default.
    pub stop_hotkey: String,
    /// One big key (or a USB big button that sends a key): press to talk, press
    /// while asked to mean no, hold to stop. Empty = off. A key name such as
    /// `Scroll_Lock` or `F13`; it never means yes.
    pub big_key: String,
    /// Overlay size, for platforms that can scale it (1.0 = normal; cclinux's
    /// GNOME overlay ignores it).
    pub scale: f32,
    /// High-contrast overlay colours, for platforms that have them (cclinux ignores it).
    pub high_contrast: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            tray: true,
            hotkey: "<Super><Alt>space".into(),
            output_dir: String::new(),
            stop_hotkey: "<Super><Alt>Escape".into(),
            big_key: String::new(),
            scale: 1.0,
            high_contrast: false,
        }
    }
}
