//! The settings window (GTK), rendered from the shared form
//! (`cc_core::settings::Form`): it holds no rules of its own.
//!
//! Opened only by the user: the tray's "Settings…", the panel's button
//! (both through `UiCommand::Settings`, which the session answers with
//! `UiEvent::Settings`) and `cclinux settings` (over the socket, or alone
//! when no assistant runs). One window at a time. While it is open the
//! hidden-apps policy hides the app's own windows from the model
//! (`Policy::private_window`), and the model's input is refused on them.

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
}

thread_local! {
    static OPEN: RefCell<Option<gtk::glib::WeakRef<gtk::ApplicationWindow>>> =
        const { RefCell::new(None) };
    static STYLED: RefCell<bool> = const { RefCell::new(false) };
}

/// Open the settings window, or bring the open one to the front.
pub fn open(app: &gtk::Application, host: Rc<SettingsHost>) {
    if let Some(w) = OPEN.with(|o| o.borrow().as_ref().and_then(|w| w.upgrade())) {
        w.present();
        return;
    }
    style();
    let w = window::build(app, host);
    OPEN.with(|o| *o.borrow_mut() = Some(w.downgrade()));
    w.present();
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
        open(app, host.clone());
    });
    app.run_with_args::<&str>(&[])
}
