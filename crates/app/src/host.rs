//! The platform pieces `cclinux` hands the assistant: the Wayland desktop (in a
//! Wayland session), the back desk, GNOME's app launcher and file index, the
//! keys (environment, then keyring) and the hidden-apps policy.

use crate::secrets::KeyStore;
use cc_assistant::Host;
use cc_core::config::Config;
use cc_core::traits::Desktop;
use cc_desktop::{WaylandDesktop, WaylandOptions};
use std::sync::Arc;

/// Whether this is a Wayland session (the only kind `cclinux` can see and drive).
pub fn is_wayland() -> bool {
    std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland")
        || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// GNOME's app launcher and file index, for the tools.
pub fn platform() -> cc_tools::Platform {
    cc_tools::Platform {
        launcher: Arc::new(cc_desktop::apps::Launcher),
        index: Some(Arc::new(cc_desktop::files::LocalSearch)),
    }
}

/// Everything platform-specific `cc_assistant::Parts::new` is built from.
pub fn build(cfg: &Config) -> anyhow::Result<Host> {
    let wayland = is_wayland();
    // The panel and the settings window are the app's own: never the model's,
    // and hidden while a settings window is open in any process.
    let privacy = cc_assistant::privacy::open_for(
        cfg,
        Some(cc_ui::panel::APP_ID),
        Some(crate::settings::open_anywhere()),
    );
    let desktop: Option<Arc<dyn Desktop>> = wayland.then(|| {
        Arc::new(WaylandDesktop::new(
            WaylandOptions {
                max_side: cfg.control.screenshot_max_side,
                jpeg_quality: cfg.control.jpeg_quality,
            },
            Some(privacy.clone()),
        )) as Arc<dyn Desktop>
    });
    if !wayland && cfg.control.screen_context {
        tracing::warn!("not a Wayland session: screen context and input are unavailable");
    }
    // Only built when background tasks could run; Parts::new also checks the
    // model can see.
    let back = cc_assistant::back_desk_wanted(cfg, wayland, true)
        .then(|| crate::back::host(cfg))
        .transpose()?;
    Ok(Host {
        desktop,
        back,
        platform: platform(),
        secrets: Arc::new(KeyStore),
        privacy,
    })
}
