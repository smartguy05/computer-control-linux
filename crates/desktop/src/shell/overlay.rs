//! Client for the overlay extension's D-Bus service.
//!
//! The extension draws what a normal Wayland app cannot: a floating status pill,
//! captions, highlights over other windows, the agent's cursor halo and the review
//! card. Coordinates are fractions (0–1) of the whole desktop, like actions.

use cc_core::{CoreError, Result};
use futures_util::StreamExt;
use tokio::sync::mpsc;

pub const SERVICE: &str = "dev.cclinux.Overlay";

#[zbus::proxy(
    interface = "dev.cclinux.Overlay1",
    default_service = "dev.cclinux.Overlay",
    default_path = "/dev/cclinux/Overlay"
)]
pub trait Overlay {
    /// Protocol version of the extension.
    #[zbus(property)]
    fn version(&self) -> zbus::Result<u32>;
    /// idle | armed | listening | thinking | speaking | acting | live
    fn set_state(&self, state: &str) -> zbus::Result<()>;
    /// role: user | assistant | status | notice. Empty text clears.
    fn caption(&self, role: &str, text: &str) -> zbus::Result<()>;
    fn highlight(&self, x: f64, y: f64, w: f64, h: f64, label: &str) -> zbus::Result<()>;
    /// Ripple where the agent is about to click / is pointing.
    fn pointer(&self, x: f64, y: f64) -> zbus::Result<()>;
    fn clear_annotations(&self) -> zbus::Result<()>;
    /// Review card; runs (approved=true) after `seconds` unless cancelled.
    fn review(&self, id: u64, title: &str, detail: &str, seconds: u32) -> zbus::Result<()>;
    /// Ask-the-user card for `confirm = "every"`: no countdown.
    fn ask(&self, id: u64, title: &str, detail: &str) -> zbus::Result<()>;
    fn dismiss(&self, id: u64) -> zbus::Result<()>;
    fn show_entry(&self) -> zbus::Result<()>;
    /// Redraw every monitor, so the screen-cast streams send a fresh frame.
    fn repaint(&self) -> zbus::Result<()>;
    /// v2: raise a running app's window (by desktop file id). False when it has
    /// no window, so the caller launches it.
    fn activate_app(&self, desktop_id: &str) -> zbus::Result<bool>;
    /// v2: for `ms`, bring windows that ask for attention to the front.
    fn focus_next(&self, ms: u32) -> zbus::Result<()>;
    /// v3: a card with the app's own buttons (`key=Label`), kept until answered
    /// (`CardResult`) or dismissed by id.
    fn card(&self, id: u64, title: &str, detail: &str, buttons: &[&str]) -> zbus::Result<()>;
    /// v3: the background-task chip on the pill; 0 hides it.
    fn set_background(&self, count: u32, text: &str) -> zbus::Result<()>;
    /// v4: draw several marks at once. `shapes` is the JSON list of an `annotate`
    /// action (arrow, label, box, point), in fractions of the whole desktop.
    fn annotate(&self, shapes: &str) -> zbus::Result<()>;
    /// v4: a floating, draggable picture that stays until the user closes it.
    fn show_image(&self, id: u64, path: &str, title: &str) -> zbus::Result<()>;
    /// v5: the windows on screen, top-most first, as the JSON list that
    /// `cc_core::privacy::regions::parse` reads.
    fn windows(&self) -> zbus::Result<String>;
    /// v5: the sensitive apps and what is allowed now (JSON), for the pill's menu.
    fn set_privacy(&self, apps: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    fn stop(&self) -> zbus::Result<()>;
    #[zbus(signal)]
    fn talk(&self) -> zbus::Result<()>;
    #[zbus(signal)]
    fn decided(&self, id: u64, decision: &str) -> zbus::Result<()>;
    #[zbus(signal)]
    fn text_submitted(&self, text: String) -> zbus::Result<()>;
    #[zbus(signal)]
    fn open_history(&self) -> zbus::Result<()>;
    #[zbus(signal)]
    fn card_result(&self, id: u64, button: &str) -> zbus::Result<()>;
    #[zbus(signal)]
    fn background_clicked(&self) -> zbus::Result<()>;
    /// v5: the pill's hidden-apps menu. action: mark | unmark | allow | hide.
    #[zbus(signal)]
    fn privacy_changed(&self, app: &str, action: &str, seconds: u32) -> zbus::Result<()>;
}

/// First extension version with `Card` and `SetBackground`.
pub const CARDS_VERSION: u32 = 3;
/// First extension version with `Annotate` and `ShowImage`.
pub const MARKS_VERSION: u32 = 4;
/// First extension version with `Windows` and `SetPrivacy` (hidden apps).
pub const PRIVACY_VERSION: u32 = 5;

/// Something the user did in the overlay.
#[derive(Debug, Clone, PartialEq)]
pub enum OverlaySignal {
    Stop,
    Talk,
    /// decision: run | skip | stop
    Decided {
        id: u64,
        decision: String,
    },
    Text(String),
    OpenHistory,
    /// v3: a button on a `Card`.
    CardResult {
        id: u64,
        button: String,
    },
    /// v3: the background-task chip.
    BackgroundClicked,
    /// v5: the hidden-apps menu (mark | unmark | allow | hide; seconds for allow,
    /// 0 = until hidden again).
    Privacy {
        app: String,
        action: String,
        seconds: u32,
    },
}

/// A connected overlay. Cheap to clone.
#[derive(Clone)]
pub struct Overlay {
    pub proxy: OverlayProxy<'static>,
    /// The extension's protocol version.
    pub version: u32,
}

fn err(e: zbus::Error) -> CoreError {
    CoreError::Desktop(format!("overlay: {e}"))
}

impl Overlay {
    /// Connect if the extension is installed and running; `None` otherwise.
    pub async fn connect() -> Option<Self> {
        let conn = zbus::Connection::session().await.ok()?;
        let proxy = OverlayProxy::new(&conn).await.ok()?;
        match proxy.version().await {
            Ok(v) => {
                tracing::info!("overlay extension v{v} connected");
                Some(Self { proxy, version: v })
            }
            Err(e) => {
                tracing::info!("overlay extension not running ({e}); using the panel");
                None
            }
        }
    }

    /// Forward the overlay's signals.
    pub async fn signals(&self) -> Result<mpsc::UnboundedReceiver<OverlaySignal>> {
        let (tx, rx) = mpsc::unbounded_channel();
        let p = &self.proxy;
        let mut stop = p.receive_stop().await.map_err(err)?;
        let mut talk = p.receive_talk().await.map_err(err)?;
        let mut decided = p.receive_decided().await.map_err(err)?;
        let mut text = p.receive_text_submitted().await.map_err(err)?;
        let mut history = p.receive_open_history().await.map_err(err)?;
        let mut card = p.receive_card_result().await.map_err(err)?;
        let mut chip = p.receive_background_clicked().await.map_err(err)?;
        let mut privacy = p.receive_privacy_changed().await.map_err(err)?;
        tokio::spawn(async move {
            loop {
                let s = tokio::select! {
                    Some(_) = stop.next() => OverlaySignal::Stop,
                    Some(_) = talk.next() => OverlaySignal::Talk,
                    Some(_) = history.next() => OverlaySignal::OpenHistory,
                    Some(_) = chip.next() => OverlaySignal::BackgroundClicked,
                    Some(m) = privacy.next() => match m.args() {
                        Ok(a) => OverlaySignal::Privacy {
                            app: a.app.to_string(),
                            action: a.action.to_string(),
                            seconds: a.seconds,
                        },
                        Err(_) => continue,
                    },
                    Some(m) = card.next() => match m.args() {
                        Ok(a) => OverlaySignal::CardResult { id: a.id, button: a.button.to_string() },
                        Err(_) => continue,
                    },
                    Some(m) = decided.next() => match m.args() {
                        Ok(a) => OverlaySignal::Decided { id: a.id, decision: a.decision.to_string() },
                        Err(_) => continue,
                    },
                    Some(m) = text.next() => match m.args() {
                        Ok(a) => OverlaySignal::Text(a.text),
                        Err(_) => continue,
                    },
                    else => break,
                };
                if tx.send(s).is_err() {
                    break;
                }
            }
        });
        Ok(rx)
    }
}
