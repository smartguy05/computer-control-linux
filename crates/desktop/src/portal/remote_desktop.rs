//! RemoteDesktop + ScreenCast session used for pointer and keyboard input.

use super::{err, tokens};
use crate::input::{self, Keys, keysym};
use ashpd::desktop::PersistMode;
use ashpd::desktop::Session;
use ashpd::desktop::remote_desktop::{
    Axis, DeviceType, KeyState, RemoteDesktop, SelectDevicesOptions,
};
use ashpd::desktop::screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType};
use cc_capture::geometry::LogicalRect;
use cc_capture::layout::{self, SharedStream};
use cc_core::Result;
use cc_core::action::Button;
use cc_core::action::keys::Chord;

const TOKEN: &str = "remote-desktop";

/// An approved input session. Dropping it ends remote control.
pub struct InputSession {
    proxy: RemoteDesktop,
    session: Session<RemoteDesktop>,
    /// The shared monitors (one ScreenCast stream each), never empty.
    pub streams: Vec<SharedStream>,
    /// Frames from those streams (silent screenshots). `None` if PipeWire failed.
    pub capture: Option<crate::capture::ScreenCapture>,
    /// What GNOME actually granted (a restored session can come back with none).
    devices: DeviceType,
}

impl InputSession {
    /// Open a session. Shows GNOME's "Allow remote interaction" dialog the first time;
    /// afterwards the saved restore token reconnects without asking.
    ///
    /// GNOME can restore a saved session with no keyboard or pointer access (seen after
    /// logging out and back in): it starts fine, then refuses every event. In that
    /// case the token is forgotten and the dialog shown again.
    pub async fn connect() -> Result<Self> {
        let token = tokens::load(TOKEN);
        let restored = token.is_some();
        let session = Self::open(token).await?;
        if session.can_input() {
            return Ok(session);
        }
        session.close().await;
        if restored {
            tracing::warn!("restored remote desktop session has no input access; asking again");
            tokens::clear(TOKEN);
            let session = Self::open(None).await?;
            if session.can_input() {
                return Ok(session);
            }
            session.close().await;
        }
        Err(err(
            "remote control was not allowed",
            "GNOME gave no keyboard or mouse access; in the dialog keep \"Allow remote interaction\" switched on",
        ))
    }

    fn can_input(&self) -> bool {
        self.devices
            .contains(DeviceType::KEYBOARD | DeviceType::POINTER)
    }

    async fn close(self) {
        let _ = self.session.close().await;
    }

    async fn open(token: Option<String>) -> Result<Self> {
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
                    // Drawn into the frames: the model sees the pointer, and moving
                    // it makes GNOME send fresh frames.
                    .set_cursor_mode(CursorMode::EMBEDDED)
                    .set_sources(SourceType::MONITOR)
                    .set_multiple(true),
            )
            .await
            .map_err(|e| err("select screen", e))?;
        let started = proxy
            .start(&session, None, Default::default())
            .await
            .map_err(|e| err("start remote desktop", e))?
            .response()
            .map_err(|e| err("remote control was not allowed", e))?;
        tracing::debug!(
            "remote desktop started: devices {:?}, restored with token: {}",
            started.devices(),
            token.is_some()
        );
        let devices = started.devices();
        // Only keep a token that restores real input access.
        if let Some(t) = started.restore_token()
            && devices.contains(DeviceType::KEYBOARD | DeviceType::POINTER)
        {
            tokens::save(TOKEN, t);
        }
        let streams: Vec<SharedStream> = started
            .streams()
            .iter()
            .filter_map(|st| {
                let (x, y) = st.position().unwrap_or((0, 0));
                let (w, h) = st.size()?;
                Some(SharedStream {
                    node: st.pipe_wire_node_id(),
                    rect: LogicalRect {
                        x: x.into(),
                        y: y.into(),
                        width: w.into(),
                        height: h.into(),
                    },
                })
            })
            .collect();
        if streams.is_empty() {
            return Err(err("remote desktop", "no screen with a size was shared"));
        }
        let capture = match screencast
            .open_pipe_wire_remote(&session, Default::default())
            .await
        {
            Ok(fd) => {
                let nodes = streams.iter().map(|s| s.node).collect();
                crate::capture::ScreenCapture::start(fd, nodes)
                    .map_err(|e| tracing::warn!("silent capture unavailable: {e}"))
                    .ok()
            }
            Err(e) => {
                tracing::warn!("silent capture unavailable: {e}");
                None
            }
        };
        if let Some(c) = &capture {
            watch_closed(&session, c.ender()).await;
        }
        Ok(Self {
            proxy,
            session,
            streams,
            capture,
            devices,
        })
    }

    /// Bounding box of the shared monitors.
    pub fn bounds(&self) -> LogicalRect {
        layout::bounds(&self.streams).expect("streams is never empty")
    }

    /// Move the pointer to a global logical point on one of the shared monitors.
    pub async fn move_to(&self, gx: f64, gy: f64) -> Result<()> {
        let (node, x, y) = layout::locate(&self.streams, gx, gy).ok_or_else(|| {
            err(
                "move pointer",
                "that spot is not on a monitor shared for remote control",
            )
        })?;
        self.proxy
            .notify_pointer_motion_absolute(&self.session, node, x, y, Default::default())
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
        let steps = input::scroll_steps(pixels);
        self.proxy
            .notify_pointer_axis_discrete(&self.session, Axis::Vertical, steps, Default::default())
            .await
            .map_err(|e| err("scroll", e))
    }

    /// Press modifiers, tap the key, release in reverse order.
    pub async fn chord(&self, chord: &Chord) -> Result<()> {
        input::chord(self, chord).await
    }

    pub async fn type_text(&self, text: &str) -> Result<()> {
        input::type_text(self, text).await
    }

    /// Forget the saved approval (next connect shows the dialog again).
    pub fn forget() {
        tokens::clear(TOKEN);
    }
}

/// When GNOME closes `session` (it does after the screen locks, or from its
/// sharing indicator), call `ended` so its frames are not served any more.
async fn watch_closed(session: &Session<RemoteDesktop>, ended: impl Fn() + Send + 'static) {
    // ashpd's own stream borrows the session; listen on an owned proxy instead.
    // The session serializes as its object path.
    let Some(path) = serde_json::to_value(session)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
    else {
        return;
    };
    let watch = async move {
        use futures_util::StreamExt;
        let conn = zbus::Connection::session().await?;
        let proxy = zbus::Proxy::new_owned(
            conn,
            "org.freedesktop.portal.Desktop",
            path,
            "org.freedesktop.portal.Session",
        )
        .await?;
        let mut closed = proxy.receive_signal("Closed").await?;
        tokio::spawn(async move {
            if closed.next().await.is_some() {
                tracing::info!(
                    "remote desktop: GNOME closed the session; reconnecting on next use"
                );
                ended();
            }
        });
        Ok::<_, zbus::Error>(())
    };
    if let Err(e) = watch.await {
        tracing::debug!("remote desktop: cannot watch for the session closing: {e}");
    }
}

impl Keys for InputSession {
    async fn keysym(&self, sym: i32, pressed: bool) -> Result<()> {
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
}
