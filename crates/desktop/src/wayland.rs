//! [`Desktop`] for GNOME on Wayland, built from the portal wrappers.

use crate::display;
use crate::portal::remote_desktop::InputSession;
use crate::portal::screenshot;
use crate::shell::clipboard::Clipboard;
use crate::shell::shield::Shield;
use async_trait::async_trait;
use cc_capture::entry::{self, Entry};
use cc_capture::geometry::{self, LogicalRect};
use cc_capture::layout;
use cc_core::Result;
use cc_core::action::keys::Chord;
use cc_core::action::{Button, Point, Rect};
use cc_core::privacy::{Hidden, HiddenApp, Policy, regions};
use cc_core::traits::{Desktop, MonitorInfo, Screenshot};
use std::sync::Arc;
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
    /// The desktop area the last screenshot showed; fractions are relative to it.
    frame: Mutex<Option<LogicalRect>>,
    /// The apps the user has hidden: blurred in screenshots, closed to input.
    shield: Option<Shield>,
    /// For pasting long or multi-line text (through the overlay extension).
    clipboard: Clipboard,
}

/// A step refused before any input was sent (a hidden app, the assistant's
/// own window): the input session is fine.
fn refused_here(e: &cc_core::CoreError) -> bool {
    match e {
        cc_core::CoreError::Hidden(_) => true,
        cc_core::CoreError::Desktop(m) => m.starts_with("own window:"),
        _ => false,
    }
}

/// Add the areas of `more` that `all` does not have yet.
fn merge(all: &mut Vec<Hidden>, more: Vec<Hidden>) {
    for h in more {
        if !all.contains(&h) {
            all.push(h);
        }
    }
}

impl WaylandDesktop {
    /// `policy`: the apps to hide from the model (`None` hides nothing).
    pub fn new(options: WaylandOptions, policy: Option<Arc<Policy>>) -> Self {
        Self {
            options,
            input: Mutex::new(None),
            frame: Mutex::new(None),
            shield: policy.map(Shield::new),
            clipboard: Clipboard::new(),
        }
    }

    /// The shield, when at least one app is marked.
    fn shield(&self) -> Option<&Shield> {
        self.shield.as_ref().filter(|s| s.is_active())
    }

    /// Refuse pointer input at a fraction of the last screenshot that is on a
    /// hidden app.
    async fn guard_point(&self, s: &InputSession, p: Point) -> Result<()> {
        // Not only with hidden apps: the assistant's own windows too.
        let Some(shield) = self.shield.as_ref() else {
            return Ok(());
        };
        let (x, y) = self.global(s, p).await;
        shield.check_point(x, y).await
    }

    /// Refuse typing and keys while a hidden app has the keyboard.
    async fn guard_keys(&self) -> Result<()> {
        match self.shield.as_ref() {
            Some(shield) => shield.check_keys().await,
            None => Ok(()),
        }
    }

    /// Connect input now (e.g. from `cclinux doctor` or a settings button).
    /// Returns the shared monitors.
    pub async fn connect_input(&self) -> Result<Vec<LogicalRect>> {
        let mut guard = self.input.lock().await;
        if guard.is_none() {
            *guard = Some(InputSession::connect().await?);
        }
        Ok(guard
            .as_ref()
            .map(|s| s.streams.iter().map(|st| st.rect).collect())
            .unwrap_or_default())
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
        // A step refused for a hidden app says nothing about the session.
        if matches!(&result, Err(e) if !refused_here(e)) {
            *self.input.lock().await = None;
        }
        result
    }

    /// The area the model should see: the shared monitors if input is connected,
    /// else the whole desktop.
    async fn target_area(&self, all: Option<LogicalRect>) -> Option<LogicalRect> {
        match self.input.lock().await.as_ref() {
            Some(s) => Some(s.bounds()),
            None => all,
        }
    }

    /// The monitors the model can choose from, in its order: the shared ones once
    /// input is connected (only those can be captured silently and clicked), else
    /// all of them.
    async fn rects(&self) -> Vec<LogicalRect> {
        let shared: Option<Vec<LogicalRect>> = self
            .input
            .lock()
            .await
            .as_ref()
            .map(|s| s.streams.iter().map(|st| st.rect).collect());
        let rects = match shared {
            Some(r) => r,
            None => display::layout()
                .await
                .unwrap_or_default()
                .iter()
                .map(|m| m.rect)
                .collect(),
        };
        layout::ordered(rects)
    }

    /// Global logical point for a fraction of the last screenshot.
    async fn global(&self, s: &InputSession, p: Point) -> (f64, f64) {
        let frame = (*self.frame.lock().await).unwrap_or_else(|| s.bounds());
        layout::to_global(frame, p)
    }

    /// Screenshot from the screen-cast streams: no flash, no shutter sound. Connects
    /// the remote-desktop session if needed (silent once approved). A session GNOME
    /// ended (after a screen lock) is replaced once, with the saved token.
    async fn cast_screenshot(&self, monitor: Option<usize>) -> Result<Screenshot> {
        match self.cast_once(monitor).await {
            Err(e) if crate::capture::is_ended_error(&e) => {
                tracing::info!("screen cast ended; reconnecting the remote desktop session");
                *self.input.lock().await = None;
                self.cast_once(monitor).await
            }
            other => other,
        }
    }

    async fn cast_once(&self, monitor: Option<usize>) -> Result<Screenshot> {
        // Only a failed connection drops the session; a capture hiccup must not
        // end remote input as well.
        let s = match self.input().await {
            Ok(s) => s,
            Err(e) => return self.check(Err(e)).await,
        };
        let capture = s
            .capture
            .as_ref()
            .ok_or_else(|| cc_core::CoreError::Desktop("no screen-cast stream".into()))?;
        if capture.is_ended() {
            return Err(crate::capture::ended_error());
        }
        // Hidden apps: the window list is read before and after the frame, and both
        // are blurred, since a window may move in between. If it did, look once more.
        let mut hidden = Vec::new();
        let mut frames = None;
        for _ in 0..2 {
            let before = match self.shield() {
                Some(shield) => {
                    let h = shield.hidden().await?;
                    shield.repaint().await;
                    h
                }
                None => Vec::new(),
            };
            frames = Some(match capture.grab().await {
                Ok(f) => f,
                Err(e) => {
                    // A still monitor has sent no frame yet; the overlay extension can
                    // make GNOME repaint it.
                    let Some(o) = crate::shell::overlay::Overlay::connect().await else {
                        return Err(e);
                    };
                    o.proxy.repaint().await.map_err(|_| e)?;
                    capture.grab().await?
                }
            });
            let after = match self.shield() {
                Some(shield) => shield.hidden().await?,
                None => Vec::new(),
            };
            let settled = before == after;
            merge(&mut hidden, before);
            merge(&mut hidden, after);
            if settled {
                break;
            }
        }
        let frames = frames.expect("the loop ran");
        let mut parts: Vec<_> = s
            .streams
            .iter()
            .map(|st| st.rect)
            .zip(frames.iter())
            .collect();
        // One monitor only: a choice that no longer exists shows them all.
        let rects = layout::ordered(parts.iter().map(|(r, _)| *r).collect());
        if let Some(one) = monitor.and_then(|n| layout::pick(&rects, n)) {
            parts.retain(|(r, _)| *r == one);
        }
        let mut img = crate::capture::compose(&parts)
            .ok_or_else(|| cc_core::CoreError::Desktop("bad screen-cast frame".into()))?;
        let bounds =
            LogicalRect::union(parts.iter().map(|(r, _)| *r)).unwrap_or_else(|| s.bounds());
        cc_capture::redact::redact(&mut img, bounds, &hidden);
        drop(s);
        *self.frame.lock().await = Some(bounds);
        geometry::prepare_image_async(
            image::DynamicImage::ImageRgb8(img),
            None,
            self.options.max_side,
            self.options.jpeg_quality,
        )
        .await
    }

    async fn move_in(&self, s: &InputSession, p: Point) -> Result<()> {
        let (x, y) = self.global(s, p).await;
        s.move_to(x, y).await
    }
}

#[async_trait]
impl Desktop for WaylandDesktop {
    async fn screenshot(&self) -> Result<Screenshot> {
        self.screenshot_of(None).await
    }

    async fn screenshot_of(&self, monitor: Option<usize>) -> Result<Screenshot> {
        // Hidden apps that cannot be hidden: no picture at all, by any route.
        if let Some(shield) = self.shield() {
            shield.hidden().await?;
        }
        match self.cast_screenshot(monitor).await {
            Ok(shot) => return Ok(shot),
            Err(e) => tracing::warn!("silent capture failed ({e}); using the screenshot portal"),
        }
        let mut hidden = match self.shield() {
            Some(shield) => shield.hidden().await?,
            None => Vec::new(),
        };
        let png = screenshot::capture().await?;
        if let Some(shield) = self.shield() {
            merge(&mut hidden, shield.hidden().await?);
        }
        let monitors = display::layout().await.unwrap_or_default();
        let all = display::bounds(&monitors);
        let one = match monitor {
            Some(n) => layout::pick(&self.rects().await, n),
            None => None,
        };
        let frame = match one {
            Some(rect) => Some(rect),
            None => self.target_area(all).await,
        };
        let mut img = image::load_from_memory(&png)
            .map_err(|e| cc_core::CoreError::Desktop(format!("bad screenshot: {e}")))?
            .to_rgb8();
        if self.shield().is_some() {
            // The portal's picture is the whole desktop; without its size in
            // logical pixels the hidden areas cannot be placed on it.
            let all = all.ok_or_else(|| {
                cc_core::CoreError::Desktop("hidden apps: the monitor layout is unknown".into())
            })?;
            cc_capture::redact::redact(&mut img, all, &hidden);
        }
        let mut crop = None;
        if monitors.len() > 1
            && let (Some(area), Some(all)) = (frame, all)
        {
            crop = display::crop_for(area, all, img.width());
        }
        *self.frame.lock().await = frame;
        geometry::prepare_image_async(
            image::DynamicImage::ImageRgb8(img),
            crop,
            self.options.max_side,
            self.options.jpeg_quality,
        )
        .await
    }

    async fn monitors(&self) -> Vec<MonitorInfo> {
        let primary = display::layout()
            .await
            .and_then(|m| m.iter().find(|m| m.primary).map(|m| m.rect));
        layout::describe(&self.rects().await, primary)
    }

    async fn shown(&self) -> Rect {
        let Some(frame) = *self.frame.lock().await else {
            return Rect::FULL;
        };
        match display::layout().await.as_deref().and_then(display::bounds) {
            Some(all) => layout::fraction_of(frame, all),
            None => Rect::FULL,
        }
    }

    async fn hidden(&self) -> Vec<HiddenApp> {
        match self.shield() {
            Some(shield) => regions::apps(&shield.hidden().await.unwrap_or_default()),
            None => Vec::new(),
        }
    }

    async fn warm_up(&self) -> Result<()> {
        let r = self.input().await.map(|_| ());
        self.check(r).await
    }

    async fn move_pointer(&self, to: Point) -> Result<()> {
        let r = async {
            let s = self.input().await?;
            self.guard_point(&s, to).await?;
            self.move_in(&s, to).await
        }
        .await;
        self.check(r).await
    }

    async fn click(&self, at: Point, button: Button, double: bool) -> Result<()> {
        let r = async {
            let s = self.input().await?;
            self.guard_point(&s, at).await?;
            self.move_in(&s, at).await?;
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
            self.guard_point(&s, at).await?;
            self.move_in(&s, at).await?;
            s.scroll(pixels).await
        }
        .await;
        self.check(r).await
    }

    async fn type_text(&self, text: &str) -> Result<()> {
        self.guard_keys().await?;
        let text = entry::normalize(text);
        let plan = match entry::plan_entry(&text, true) {
            Entry::Type => Entry::Type,
            _ if self.clipboard.available().await => Entry::Paste,
            _ => entry::plan_entry(&text, false),
        };
        let r = match plan {
            Entry::Paste => self.clipboard.paste(&*self.input().await?, &text).await,
            Entry::Lines => crate::input::type_lines(&*self.input().await?, &text).await,
            Entry::Type => self.input().await?.type_text(&text).await,
        };
        self.check(r).await
    }

    async fn key(&self, chord: &Chord) -> Result<()> {
        self.guard_keys().await?;
        let r = self.input().await?.chord(chord).await;
        self.check(r).await
    }
}
