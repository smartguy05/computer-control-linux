//! Installed applications (freedesktop `.desktop` entries) and launching them.

mod desktop_entry;
mod launch;

pub use desktop_entry::{DesktopEntry, find_best, installed, parse};
pub use launch::{launch, open_path};
