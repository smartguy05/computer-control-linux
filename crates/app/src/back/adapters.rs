//! The back desk behind the assistant's small traits: its lifecycle
//! ([`BackDeskLife`]) and the peek view's frames and input ([`PeekSource`]).
//! `cc_core::traits::BackDesk` is implemented by `BackDesktop` itself.

use async_trait::async_trait;
use cc_assistant::{BackDeskLife, PeekFrame, PeekSource};
use cc_core::Result;
use cc_core::action::Button;
use cc_desktop::backdesk::{BackDesk, BackDesktop};
use std::sync::Arc;

/// Starting and stopping the headless gnome-shell.
pub struct Life(pub Arc<BackDesk>);

#[async_trait]
impl BackDeskLife for Life {
    async fn reap_leftovers(&self) {
        self.0.reap_leftovers().await;
    }
    fn watch_idle(&self) {
        self.0.watch_idle();
    }
    async fn stop(&self) {
        self.0.stop().await;
    }
    fn ready(&self) -> bool {
        cc_desktop::backdesk::installed()
    }
    fn could_not_start(&self) -> bool {
        self.0.could_not_start()
    }
}

/// Raw frames and pixel-level input for the peek window.
pub struct Peek(pub BackDesktop);

#[async_trait]
impl PeekSource for Peek {
    fn size(&self) -> (u32, u32) {
        let o = self.0.desk().options();
        (o.width, o.height)
    }
    async fn frame(&self) -> Result<Option<PeekFrame>> {
        let frame = self.0.frame().await?;
        Ok(frame.to_rgb().map(|img| {
            let (width, height) = (img.width(), img.height());
            PeekFrame {
                width,
                height,
                rgb: img.into_raw(),
            }
        }))
    }
    async fn move_pixels(&self, x: f64, y: f64) -> Result<()> {
        self.0.move_pixels(x, y).await
    }
    async fn button(&self, button: Button, pressed: bool) -> Result<()> {
        self.0.button(button, pressed).await
    }
    async fn wheel(&self, steps: i32) -> Result<()> {
        self.0.wheel(steps).await
    }
    async fn keysym(&self, keysym: u32, pressed: bool) -> Result<()> {
        self.0.keysym(keysym as i32, pressed).await
    }
}
