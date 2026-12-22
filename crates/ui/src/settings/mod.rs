//! The settings window (GTK), rendered from the shared form
//! (`cc_core::settings::Form`): it holds no rules of its own.
//!
//! Opened only by the user: the tray's "Settings…", the panel's button
//! (both through `UiCommand::Settings`, which the session answers with
//! `UiEvent::Settings`) and `cclinux settings` (over the socket, or alone
//! when no assistant runs). The session does not open it while the model is
//! working on the desktop (the click could be the model's: the tray's menu is
//! drawn by the shell, and without the overlay extension the panel is not
//! guarded). One window at a time, whichever process opened it: the window
//! holds a lock while open ([`SettingsHost::claim`]). While it is open every
//! policy that screenshots for a model hides the app's own windows (this
//! process's through `Policy::private_window`, every process's through the
//! lock: `Policy::with_open_elsewhere`), and the model's input is refused on them.

mod focus;
mod pages;
mod rows;
mod window;

use cc_assistant::settings::Activity;
use cc_core::privacy::Policy;
use cc_core::settings::{DeviceKind, Keys};
use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedSender;

use crate::UiCommand;

/// The device names the platform finds (cc-audio's list on Linux).
pub type Devices = Arc<dyn Fn(DeviceKind) -> Vec<String> + Send + Sync>;

/// Take the "a settings window is open" lock for as long as the guard it
/// returns lives; `None` when a window is open already (in any process).
pub type Claim = Arc<dyn Fn() -> Option<Box<dyn std::any::Any>> + Send + Sync>;

/// Whether the saved settings can start the assistant (`Err`: what to fix).
pub type Check = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

/// Said when a settings window is open already in another process.
pub const ALREADY_OPEN: &str = "The settings window is already open.";

/// What the settings window needs from the binary.
pub struct SettingsHost {
    /// The config file.
    pub path: PathBuf,
    /// Where keys are kept (never read back).
    pub keys: Arc<dyn Keys>,
    /// The hidden-apps policy of the running assistant: its own windows are
    /// hidden while the window is open. `None` when no assistant runs here.
    pub privacy: Option<Arc<Policy>>,
    pub devices: Devices,
    /// To restart the running assistant after Save; `None` when none runs.
    pub commands: Option<UnboundedSender<UiCommand>>,
    /// What the running assistant is doing, followed by the binary from every
    /// UI event (also those only its overlay shows), so a restart asks first.
    pub activity: Arc<Mutex<Activity>>,
    /// The lock that says a settings window is open.
    pub claim: Claim,
    /// Checked after Save, before any restart.
    pub check: Check,
}

thread_local! {
    static OPEN: RefCell<Option<gtk::glib::WeakRef<gtk::ApplicationWindow>>> =
        const { RefCell::new(None) };
    static STYLED: RefCell<bool> = const { RefCell::new(false) };
}

/// Open the settings window, or bring this process's open one to the front.
/// False when another process has one open (nothing is opened).
pub fn open(app: &gtk::Application, host: Rc<SettingsHost>) -> bool {
    if let Some(w) = OPEN.with(|o| o.borrow().as_ref().and_then(|w| w.upgrade())) {
        w.present();
        return true;
    }
    let Some(lock) = (host.claim)() else {
        return false;
    };
    style();
    let w = window::build(app, host, lock);
    OPEN.with(|o| *o.borrow_mut() = Some(w.downgrade()));
    w.present();
    true
}

fn style() {
    if STYLED.with(|s| s.replace(true)) {
        return;
    }
    let provider = gtk::CssProvider::new();
    provider.load_from_data(include_str!("../settings.css"));
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// `cclinux settings` with no assistant running: the window alone, until it
/// is closed.
pub fn standalone(host: SettingsHost) -> gtk::glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id(crate::panel::APP_ID)
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    let host = Rc::new(host);
    app.connect_activate(move |app| {
        if !open(app, host.clone()) {
            println!("{ALREADY_OPEN}");
        }
    });
    app.run_with_args::<&str>(&[])
}
