//! [`Desktop`] for GNOME on Wayland, built from the portal wrappers.

use crate::display::{self, MonitorRect};
use crate::geometry::{self, LogicalRect};
use crate::portal::remote_desktop::InputSession;
use crate::portal::screenshot;
use async_trait::async_trait;
use cc_core::Result;
use cc_core::action::keys::Chord;
use cc_core::action::{Button, Point};
use cc_core::traits::{Desktop, Screenshot};
use tokio::sync::{MappedMutexGuard, Mutex, MutexGuard};

/// Screenshot sizing.
#[derive(Debug, Clone, Copy)]
pub struct WaylandOptions {
    pub max_side: u32,
    pub jpeg_quality: u8,
}

impl Default for WaylandOptions {
    fn default() -> Self {
        Self {
            max_side: 1568,
            jpeg_quality: 80,
        }
    }
}

/// The real desktop. Input is connected lazily, on the first input action, because
/// connecting may show a consent dialog.
pub struct WaylandDesktop {
    options: WaylandOptions,
    input: Mutex<Option<InputSession>>,
}

impl WaylandDesktop {
    pub fn new(options: WaylandOptions) -> Self {
        Self {
            options,
            input: Mutex::new(None),
        }
    }

    /// Connect input now (e.g. from `cclinux doctor` or a settings button).
    pub async fn connect_input(&self) -> Result<LogicalRect> {
        let mut guard = self.input.lock().await;
        if guard.is_none() {
            *guard = Some(InputSession::connect().await?);
        }
        Ok(guard.as_ref().map(|s| s.area).unwrap_or(LogicalRect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        }))
    }

    /// Lock the input session, connecting first if needed.
    async fn input(&self) -> Result<MappedMutexGuard<'_, InputSession>> {
        let mut guard = self.input.lock().await;
        if guard.is_none() {
            *guard = Some(InputSession::connect().await?);
        }
        Ok(MutexGuard::map(guard, |g| {
            g.as_mut().expect("connected above")
        }))
    }

    /// Drop the session after a failure (it may have been stopped from GNOME's indicator),
    /// so the next action reconnects.
    async fn check<T>(&self, result: Result<T>) -> Result<T> {
        if result.is_err() {
            *self.input.lock().await = None;
        }
        result
    }

    /// The monitor the model should see: the input monitor if connected, else the primary one.
    async fn target_area(&self, monitors: &[MonitorRect]) -> Option<LogicalRect> {
        if let Some(s) = self.input.lock().await.as_ref() {
            return Some(s.area);
        }
        monitors
            .iter()
            .find(|m| m.primary)
            .or(monitors.first())
            .map(|m| m.rect)
    }
}

#[async_trait]
impl Desktop for WaylandDesktop {
    async fn screenshot(&self) -> Result<Screenshot> {
        let png = screenshot::capture().await?;
        let mut crop = None;
        if let Some(monitors) = display::layout().await.filter(|m| m.len() > 1)
            && let (Some(area), Some(all)) = (
                self.target_area(&monitors).await,
                display::bounds(&monitors),
            )
        {
            let width = image::load_from_memory(&png)
                .map(|i| i.width())
                .unwrap_or(0);
            crop = display::crop_for(area, all, width);
        }
        geometry::prepare(&png, crop, self.options.max_side, self.options.jpeg_quality)
    }

    async fn move_pointer(&self, to: Point) -> Result<()> {
        let r = self.input().await?.move_to(to).await;
        self.check(r).await
    }

    async fn click(&self, at: Point, button: Button, double: bool) -> Result<()> {
        let r = async {
            let s = self.input().await?;
            s.move_to(at).await?;
            tokio::time::sleep(std::time::Duration::from_millis(40)).await;
            for _ in 0..if double { 2 } else { 1 } {
                s.button(button, true).await?;
                s.button(button, false).await?;
                tokio::time::sleep(std::time::Duration::from_millis(60)).await;
            }
            Ok(())
        }
        .await;
        self.check(r).await
    }

    async fn scroll(&self, at: Point, pixels: i32) -> Result<()> {
        let r = async {
            let s = self.input().await?;
            s.move_to(at).await?;
            s.scroll(pixels).await
        }
        .await;
        self.check(r).await
    }

    async fn type_text(&self, text: &str) -> Result<()> {
        let r = self.input().await?.type_text(text).await;
        self.check(r).await
    }

    async fn key(&self, chord: &Chord) -> Result<()> {
        let r = self.input().await?.chord(chord).await;
        self.check(r).await
    }
}
