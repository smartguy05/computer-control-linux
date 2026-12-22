//! [`Desktop`] for the back desk: what the background agent sees and drives.

use super::BackDesk;
use crate::capture::Frame;
use crate::input::{self, keysym};
use async_trait::async_trait;
use cc_capture::geometry::{self, LogicalRect};
use cc_capture::layout;
use cc_core::action::keys::Chord;
use cc_core::action::{Button, Point};
use cc_core::traits::{Desktop, Screenshot};
use cc_core::{CoreError, Result};
use std::sync::Arc;
use std::time::Duration;

/// Screenshot sizing for the model.
#[derive(Debug, Clone, Copy)]
pub struct ShotOptions {
    pub max_side: u32,
    pub jpeg_quality: u8,
}

/// The back desk as a [`Desktop`]. Cheap to clone.
#[derive(Clone)]
pub struct BackDesktop {
    desk: Arc<BackDesk>,
    shot: ShotOptions,
    /// Where the pointer is, in monitor pixels (to nudge it for a fresh frame).
    pointer: Arc<std::sync::Mutex<(f64, f64)>>,
}

impl BackDesktop {
    pub fn new(desk: Arc<BackDesk>, max_side: u32, jpeg_quality: u8) -> Self {
        Self {
            desk,
            shot: ShotOptions {
                max_side,
                jpeg_quality,
            },
            pointer: Arc::new(std::sync::Mutex::new((0.0, 0.0))),
        }
    }

    pub fn desk(&self) -> &Arc<BackDesk> {
        &self.desk
    }

    fn monitor(&self) -> LogicalRect {
        let o = self.desk.options();
        LogicalRect {
            x: 0.0,
            y: 0.0,
            width: o.width.into(),
            height: o.height.into(),
        }
    }

    /// A fresh raw frame. GNOME sends frames only when something is redrawn, and
    /// the capture keeps one only when asked, so a window that appeared since the
    /// last look would be missed: nudging the (embedded) pointer forces a redraw.
    pub async fn frame(&self) -> Result<Frame> {
        let s = self.desk.session().await?;
        let (x, y) = *self.pointer.lock().unwrap();
        let nudge = if x >= 1.0 { x - 1.0 } else { x + 1.0 };
        s.move_to(nudge, y).await?;
        let grabbed = s.capture.grab().await;
        s.move_to(x, y).await?;
        let frames = match grabbed {
            Ok(f) => f,
            Err(_) => s.capture.grab().await?,
        };
        frames
            .into_iter()
            .next()
            .ok_or_else(|| CoreError::Desktop("back desk: no frame".into()))
    }

    /// Monitor pixels for a fraction of the screen.
    fn pixels(&self, p: Point) -> (f64, f64) {
        layout::to_global(self.monitor(), p)
    }

    /// Move to a point given in monitor pixels (the peek window's take-over).
    pub async fn move_pixels(&self, x: f64, y: f64) -> Result<()> {
        self.desk.session().await?.move_to(x, y).await?;
        *self.pointer.lock().unwrap() = (x, y);
        Ok(())
    }

    /// Press or release a button (the peek window's take-over).
    pub async fn button(&self, button: Button, pressed: bool) -> Result<()> {
        self.desk
            .session()
            .await?
            .button(keysym::button(button), pressed)
            .await
    }

    /// Press or release a keysym (the peek window's take-over).
    pub async fn keysym(&self, sym: i32, pressed: bool) -> Result<()> {
        use crate::input::Keys;
        self.desk.session().await?.keysym(sym, pressed).await
    }

    /// Scroll by wheel steps (positive scrolls down).
    pub async fn wheel(&self, steps: i32) -> Result<()> {
        self.desk.session().await?.scroll_steps(steps).await
    }
}

#[async_trait]
impl Desktop for BackDesktop {
    async fn screenshot(&self) -> Result<Screenshot> {
        let frame = self.frame().await?;
        let rect = self.monitor();
        let img = crate::capture::compose(&[(rect, &frame)])
            .ok_or_else(|| CoreError::Desktop("back desk: bad frame".into()))?;
        geometry::prepare_image_async(
            image::DynamicImage::ImageRgb8(img),
            None,
            self.shot.max_side,
            self.shot.jpeg_quality,
        )
        .await
    }

    async fn warm_up(&self) -> Result<()> {
        self.desk.session().await.map(|_| ())
    }

    async fn move_pointer(&self, to: Point) -> Result<()> {
        let (x, y) = self.pixels(to);
        self.move_pixels(x, y).await
    }

    async fn click(&self, at: Point, button: Button, double: bool) -> Result<()> {
        let (x, y) = self.pixels(at);
        let s = self.desk.session().await?;
        s.move_to(x, y).await?;
        *self.pointer.lock().unwrap() = (x, y);
        tokio::time::sleep(Duration::from_millis(40)).await;
        let code = keysym::button(button);
        for _ in 0..if double { 2 } else { 1 } {
            s.button(code, true).await?;
            s.button(code, false).await?;
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
        Ok(())
    }

    async fn scroll(&self, at: Point, pixels: i32) -> Result<()> {
        let (x, y) = self.pixels(at);
        let s = self.desk.session().await?;
        s.move_to(x, y).await?;
        *self.pointer.lock().unwrap() = (x, y);
        s.scroll_steps(input::scroll_steps(pixels)).await
    }

    async fn type_text(&self, text: &str) -> Result<()> {
        let s = self.desk.session().await?;
        input::enter_without_clipboard(&*s, text).await
    }

    async fn key(&self, chord: &Chord) -> Result<()> {
        let s = self.desk.session().await?;
        input::chord(&*s, chord).await
    }
}
