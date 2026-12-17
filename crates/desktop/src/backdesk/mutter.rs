//! Mutter's own RemoteDesktop and ScreenCast APIs, on the back desk's private bus.
//!
//! These are what the portals use underneath. On a bus we own there is no portal,
//! so there is no consent dialog. A Mutter session lives as long as the D-Bus
//! connection that created it, so [`MutterSession`] keeps its connection open.

use crate::capture::ScreenCapture;
use crate::input::Keys;
use cc_core::{CoreError, Result};
use futures_util::StreamExt;
use std::collections::HashMap;
use std::time::Duration;
use zbus::{OwnedObjectPath, Variant as Value};

#[zbus::proxy(
    interface = "org.gnome.Mutter.RemoteDesktop",
    default_service = "org.gnome.Mutter.RemoteDesktop",
    default_path = "/org/gnome/Mutter/RemoteDesktop"
)]
trait RemoteDesktop {
    fn create_session(&self) -> zbus::Result<OwnedObjectPath>;
}

#[zbus::proxy(
    interface = "org.gnome.Mutter.RemoteDesktop.Session",
    default_service = "org.gnome.Mutter.RemoteDesktop"
)]
trait RemoteDesktopSession {
    #[zbus(property)]
    fn session_id(&self) -> zbus::Result<String>;
    fn start(&self) -> zbus::Result<()>;
    fn stop(&self) -> zbus::Result<()>;
    fn notify_pointer_motion_absolute(&self, stream: &str, x: f64, y: f64) -> zbus::Result<()>;
    fn notify_pointer_button(&self, button: i32, pressed: bool) -> zbus::Result<()>;
    fn notify_pointer_axis_discrete(&self, axis: u32, steps: i32) -> zbus::Result<()>;
    fn notify_keyboard_keysym(&self, keysym: u32, pressed: bool) -> zbus::Result<()>;
}

#[zbus::proxy(
    interface = "org.gnome.Mutter.ScreenCast",
    default_service = "org.gnome.Mutter.ScreenCast",
    default_path = "/org/gnome/Mutter/ScreenCast"
)]
trait ScreenCast {
    fn create_session(&self, properties: HashMap<&str, Value<'_>>)
    -> zbus::Result<OwnedObjectPath>;
}

#[zbus::proxy(
    interface = "org.gnome.Mutter.ScreenCast.Session",
    default_service = "org.gnome.Mutter.ScreenCast"
)]
trait ScreenCastSession {
    fn record_monitor(
        &self,
        connector: &str,
        properties: HashMap<&str, Value<'_>>,
    ) -> zbus::Result<OwnedObjectPath>;
}

#[zbus::proxy(
    interface = "org.gnome.Mutter.ScreenCast.Stream",
    default_service = "org.gnome.Mutter.ScreenCast"
)]
trait ScreenCastStream {
    #[zbus(signal)]
    fn pipe_wire_stream_added(&self, node_id: u32) -> zbus::Result<()>;
}

/// Mutter's cursor modes: drawn into the frames, so the model sees the pointer.
const CURSOR_EMBEDDED: u32 = 1;
/// An empty connector records the primary monitor (the one virtual monitor).
const CONNECTOR: &str = "";

fn err(what: &str, e: impl std::fmt::Display) -> CoreError {
    CoreError::Desktop(format!("back desk {what}: {e}"))
}

/// Input and frames for the back desk's one virtual monitor.
pub struct MutterSession {
    _conn: zbus::Connection,
    rd: RemoteDesktopSessionProxy<'static>,
    stream: String,
    pub capture: ScreenCapture,
}

impl MutterSession {
    /// Open a remote desktop session with a screen cast of the monitor.
    pub async fn open(bus_address: &str) -> Result<Self> {
        let conn = zbus::connection::Builder::address(bus_address)
            .build()
            .await
            .map_err(|e| err("bus", e))?;
        let rd_path = RemoteDesktopProxy::new(&conn)
            .await
            .map_err(|e| err("remote desktop", e))?
            .create_session()
            .await
            .map_err(|e| err("remote desktop session", e))?;
        let rd = RemoteDesktopSessionProxy::builder(&conn)
            .path(rd_path)
            .build()
            .await
            .map_err(|e| err("session", e))?;
        let id = rd.session_id().await.map_err(|e| err("session id", e))?;
        let sc_path = ScreenCastProxy::new(&conn)
            .await
            .map_err(|e| err("screen cast", e))?
            .create_session(HashMap::from([(
                "remote-desktop-session-id",
                Value::from(id.as_str()),
            )]))
            .await
            .map_err(|e| err("screen cast session", e))?;
        let sc = ScreenCastSessionProxy::builder(&conn)
            .path(sc_path)
            .build()
            .await
            .map_err(|e| err("screen cast session", e))?;
        let stream_path = sc
            .record_monitor(
                CONNECTOR,
                HashMap::from([("cursor-mode", Value::from(CURSOR_EMBEDDED))]),
            )
            .await
            .map_err(|e| err("record monitor", e))?;
        let stream = ScreenCastStreamProxy::builder(&conn)
            .path(stream_path.clone())
            .build()
            .await
            .map_err(|e| err("stream", e))?;
        let mut added = stream
            .receive_pipe_wire_stream_added()
            .await
            .map_err(|e| err("stream signal", e))?;
        rd.start().await.map_err(|e| err("start", e))?;
        let node = tokio::time::timeout(Duration::from_secs(5), added.next())
            .await
            .ok()
            .flatten()
            .ok_or_else(|| err("stream", "no PipeWire node"))?
            .args()
            .map_err(|e| err("stream node", e))?
            .node_id;
        let capture = ScreenCapture::start_default(vec![node])?;
        Ok(Self {
            _conn: conn,
            rd,
            stream: stream_path.to_string(),
            capture,
        })
    }

    /// Move to a point in monitor pixels.
    pub async fn move_to(&self, x: f64, y: f64) -> Result<()> {
        self.rd
            .notify_pointer_motion_absolute(&self.stream, x, y)
            .await
            .map_err(|e| err("move pointer", e))
    }

    /// `button` is an evdev code (`input::keysym::button`).
    pub async fn button(&self, button: i32, pressed: bool) -> Result<()> {
        self.rd
            .notify_pointer_button(button, pressed)
            .await
            .map_err(|e| err("click", e))
    }

    /// Vertical wheel steps (positive scrolls down).
    pub async fn scroll_steps(&self, steps: i32) -> Result<()> {
        self.rd
            .notify_pointer_axis_discrete(0, steps)
            .await
            .map_err(|e| err("scroll", e))
    }

    pub async fn close(&self) {
        let _ = self.rd.stop().await;
    }
}

impl Keys for MutterSession {
    async fn keysym(&self, sym: i32, pressed: bool) -> Result<()> {
        self.rd
            .notify_keyboard_keysym(sym as u32, pressed)
            .await
            .map_err(|e| err("key", e))
    }
}
