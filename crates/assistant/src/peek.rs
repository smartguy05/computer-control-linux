//! The live view of the back desk ("peek"): the types the view and the app
//! exchange, and [`PeekSource`], what the back desk offers the stream.

use async_trait::async_trait;
use cc_core::Result;
use cc_core::action::Button;
use cc_core::workers::Coordinator;
use std::sync::Arc;

// TEMPORARY (red phase of C5): these types move here from `cc_ui::peek`, which
// then re-exports them.
pub use cc_ui::peek::{PeekControl, PeekFrame, PeekInput, PeekLink};

/// The back desk as the peek stream sees it: raw frames out, pixel-level input in.
#[async_trait]
pub trait PeekSource: Send + Sync {
    /// The back desk's screen in pixels (width, height).
    fn size(&self) -> (u32, u32);
    /// A fresh frame as packed RGB; `Ok(None)` when there is none to show yet.
    async fn frame(&self) -> Result<Option<PeekFrame>>;
    /// Move the pointer to a pixel of the back desk's screen.
    async fn move_pixels(&self, x: f64, y: f64) -> Result<()>;
    async fn button(&self, button: Button, pressed: bool) -> Result<()>;
    /// Wheel steps, positive scrolls down.
    async fn wheel(&self, steps: i32) -> Result<()>;
    /// An X keysym (what the view sends, see [`PeekInput::Key`]).
    async fn keysym(&self, keysym: u32, pressed: bool) -> Result<()>;
}

/// Start streaming `source` to a view: frames out at about 5 fps, the view's
/// input in (fractions turned into the source's pixels), and take-over pausing
/// the background task on `coordinator`. The view ends it by closing.
pub fn stream(source: Arc<dyn PeekSource>, coordinator: Arc<Coordinator>) -> PeekLink {
    let _ = (source, coordinator);
    todo!("C5: move crates/app/src/background/peek.rs here behind PeekSource")
}
