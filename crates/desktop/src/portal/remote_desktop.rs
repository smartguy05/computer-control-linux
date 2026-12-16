//! RemoteDesktop + ScreenCast session used for pointer and keyboard input.

use super::{err, tokens};
use crate::geometry::LogicalRect;
use crate::input::keysym;
use ashpd::desktop::PersistMode;
use ashpd::desktop::Session;
use ashpd::desktop::remote_desktop::{
    Axis, DeviceType, KeyState, RemoteDesktop, SelectDevicesOptions,
};
use ashpd::desktop::screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType};
use cc_core::Result;
use cc_core::action::keys::Chord;
use cc_core::action::{Button, Point};

const TOKEN: &str = "remote-desktop";

/// An approved input session. Dropping it ends remote control.
pub struct InputSession {
    proxy: RemoteDesktop,
    session: Session<RemoteDesktop>,
    /// PipeWire node of the shared monitor (absolute motion is relative to it).
    stream: u32,
    /// The shared monitor in logical coordinates.
    pub area: LogicalRect,
}

impl InputSession {
    /// Open a session. Shows GNOME's "Allow remote interaction" dialog the first time;
    /// afterwards the saved restore token reconnects without asking.
    pub async fn connect() -> Result<Self> {
        let proxy = RemoteDesktop::new()
            .await
            .map_err(|e| err("RemoteDesktop portal unavailable", e))?;
        let screencast = Screencast::new()
            .await
            .map_err(|e| err("ScreenCast portal unavailable", e))?;
        let session = proxy
            .create_session(Default::default())
            .await
            .map_err(|e| err("create session", e))?;
        let token = tokens::load(TOKEN);
        proxy
            .select_devices(
                &session,
                SelectDevicesOptions::default()
                    .set_devices(DeviceType::KEYBOARD | DeviceType::POINTER)
                    .set_persist_mode(PersistMode::ExplicitlyRevoked)
                    .set_restore_token(token.as_deref()),
            )
            .await
            .map_err(|e| err("select devices", e))?;
        screencast
            .select_sources(
                &session,
                SelectSourcesOptions::default()
                    .set_cursor_mode(CursorMode::HIDDEN)
                    .set_sources(SourceType::MONITOR)
                    .set_multiple(false),
            )
            .await
            .map_err(|e| err("select screen", e))?;
        let started = proxy
            .start(&session, None, Default::default())
            .await
            .map_err(|e| err("start remote desktop", e))?
            .response()
            .map_err(|e| err("remote control was not allowed", e))?;
        if let Some(t) = started.restore_token() {
            tokens::save(TOKEN, t);
        }
        let stream = started
            .streams()
            .first()
            .ok_or_else(|| err("remote desktop", "no screen was shared"))?;
        let (x, y) = stream.position().unwrap_or((0, 0));
        let (w, h) = stream
            .size()
            .ok_or_else(|| err("remote desktop", "shared screen has no size"))?;
        let area = LogicalRect {
            x: x.into(),
            y: y.into(),
            width: w.into(),
            height: h.into(),
        };
        let node = stream.pipe_wire_node_id();
        Ok(Self {
            proxy,
            session,
            stream: node,
            area,
        })
    }

    pub async fn move_to(&self, p: Point) -> Result<()> {
        let (x, y) = self.area.to_stream(p);
        self.proxy
            .notify_pointer_motion_absolute(&self.session, self.stream, x, y, Default::default())
            .await
            .map_err(|e| err("move pointer", e))
    }

    pub async fn button(&self, b: Button, pressed: bool) -> Result<()> {
        let state = if pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        };
        self.proxy
            .notify_pointer_button(&self.session, keysym::button(b), state, Default::default())
            .await
            .map_err(|e| err("click", e))
    }

    /// Scroll by whole wheel steps; positive `pixels` scrolls up (≈ 100 px per step).
    pub async fn scroll(&self, pixels: i32) -> Result<()> {
        let steps = -(pixels.signum() * ((pixels.abs() + 50) / 100).max(1));
        self.proxy
            .notify_pointer_axis_discrete(&self.session, Axis::Vertical, steps, Default::default())
            .await
            .map_err(|e| err("scroll", e))
    }

    pub async fn keysym(&self, sym: i32, pressed: bool) -> Result<()> {
        let state = if pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        };
        self.proxy
            .notify_keyboard_keysym(&self.session, sym, state, Default::default())
            .await
            .map_err(|e| err("key", e))
    }

    /// Press modifiers, tap the key, release in reverse order.
    pub async fn chord(&self, chord: &Chord) -> Result<()> {
        let mods: Vec<i32> = chord
            .modifiers
            .iter()
            .map(|m| keysym::modifier(*m))
            .collect();
        for m in &mods {
            self.keysym(*m, true).await?;
        }
        let tapped = match chord.key {
            Some(k) => {
                let sym = keysym::key(k);
                let down = self.keysym(sym, true).await;
                let up = self.keysym(sym, false).await;
                down.and(up)
            }
            None => Ok(()),
        };
        for m in mods.iter().rev() {
            self.keysym(*m, false).await?;
        }
        tapped
    }

    pub async fn type_text(&self, text: &str) -> Result<()> {
        for c in text.chars() {
            let sym = keysym::char_keysym(c);
            self.keysym(sym, true).await?;
            self.keysym(sym, false).await?;
            tokio::time::sleep(std::time::Duration::from_millis(8)).await;
        }
        Ok(())
    }

    /// Forget the saved approval (next connect shows the dialog again).
    pub fn forget() {
        tokens::clear(TOKEN);
    }
}
