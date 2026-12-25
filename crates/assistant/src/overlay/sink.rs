//! [`OverlaySink`]: the on-screen overlay as the assistant drives it. One method
//! per overlay operation the bridge uses. `cclinux` implements it over D-Bus
//! (`dev.cclinux.Overlay1`, the GNOME Shell extension); a Windows binary would
//! draw the same things in its own windows.

use async_trait::async_trait;
use cc_core::Result;

/// What the connected overlay can show, beyond the basic pill, captions,
/// highlights, pointer and review cards. The binary fills it in from what it
/// knows about its overlay (for `cclinux`, the extension's protocol version).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OverlayCaps {
    /// Cards with the app's own buttons ([`OverlaySink::card`]). Without them,
    /// hand-offs become captions and background approvals plain Allow cards.
    pub cards: bool,
    /// Several marks at once and floating pictures ([`OverlaySink::annotate`],
    /// [`OverlaySink::show_image`]). Without them, marks become highlights.
    pub marks: bool,
    /// The hidden-apps menu ([`OverlaySink::set_privacy`]).
    pub privacy: bool,
}

/// The overlay's operations. Errors are logged and otherwise ignored: the
/// overlay is a view, and the assistant keeps going without it.
#[async_trait]
pub trait OverlaySink: Send + Sync {
    /// The pill's state: idle, armed, followup, listening, thinking, acting,
    /// speaking or live.
    async fn set_state(&self, state: &str) -> Result<()>;
    /// A caption line; `role` is user, assistant, status or notice.
    async fn caption(&self, role: &str, text: &str) -> Result<()>;
    /// A box around an area, in fractions of the whole desktop.
    async fn highlight(&self, x: f64, y: f64, width: f64, height: f64, label: &str) -> Result<()>;
    /// Move the pointer marker.
    async fn pointer(&self, x: f64, y: f64) -> Result<()>;
    /// Remove highlights, marks and the pointer.
    async fn clear_annotations(&self) -> Result<()>;
    /// A countdown card: the step runs after `seconds` unless cancelled.
    async fn review(&self, id: u64, title: &str, detail: &str, seconds: u32) -> Result<()>;
    /// An Allow / Skip / Stop card that waits for an answer.
    async fn ask(&self, id: u64, title: &str, detail: &str) -> Result<()>;
    /// Remove review cards; 0 removes them all.
    async fn dismiss(&self, id: u64) -> Result<()>;
    /// Open the text box.
    async fn show_entry(&self) -> Result<()>;
    /// A card with the app's buttons (`key=Label`). Needs [`OverlayCaps::cards`].
    async fn card(&self, id: u64, title: &str, detail: &str, buttons: &[String]) -> Result<()>;
    /// Background tasks running or queued (the pill's chip).
    async fn set_background(&self, count: u32) -> Result<()>;
    /// [`set_background`](Self::set_background) with the chip's words
    /// (`overlay::background_words`; empty: the overlay's own). The default
    /// drops the words, so an overlay without them keeps its count.
    async fn set_background_text(&self, count: u32, text: &str) -> Result<()> {
        let _ = text;
        self.set_background(count).await
    }
    /// Several marks at once, as the JSON list of shapes. Needs [`OverlayCaps::marks`].
    async fn annotate(&self, shapes_json: &str) -> Result<()>;
    /// A floating picture, kept until the user closes it. Needs [`OverlayCaps::marks`].
    async fn show_image(&self, id: u64, path: &str, title: &str) -> Result<()>;
    /// The hidden apps (JSON) for the pill's menu. Needs [`OverlayCaps::privacy`].
    async fn set_privacy(&self, apps_json: &str) -> Result<()>;
}
