//! Installed applications (freedesktop `.desktop` entries) and launching them.

mod desktop_entry;
mod launch;
mod launcher;
mod reveal;

pub(crate) use desktop_entry::entry_file;
pub use desktop_entry::{DesktopEntry, find_best, installed, parse};
pub use launch::{launch, launch_file, open_path};
pub use launcher::Launcher;
