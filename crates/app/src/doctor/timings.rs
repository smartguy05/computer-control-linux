//! `cclinux doctor --timings`: the shared probes (`cc_assistant::probe`) on this
//! machine's config: speech to text per engine, local whisper cold and warm, a
//! tiny model request, the reply voice to its first audio (never played) and a
//! screenshot through the Wayland desktop. Prints one line per probe.

use crate::secrets::{self, KeyStore};
use cc_core::config::Config;
use cc_core::traits::{ChatModel, Desktop};
use cc_desktop::{WaylandDesktop, WaylandOptions};
use std::sync::Arc;

/// Run the probes and print what they measured.
pub async fn run(cfg: &Config) -> anyhow::Result<()> {
    println!("Timings (no microphone, nothing played; uses the network)");
    let model: Option<Arc<dyn ChatModel>> =
        match cc_providers::chat_model(&cfg.model, secrets::get(cfg.model.provider)) {
            Ok(m) => Some(m),
            Err(e) => {
                println!("  ✗ model: {e}");
                None
            }
        };
    let desktop = crate::host::is_wayland().then(|| {
        Arc::new(WaylandDesktop::new(
            WaylandOptions {
                max_side: cfg.control.screenshot_max_side,
                jpeg_quality: cfg.control.jpeg_quality,
            },
            Some(cc_assistant::privacy::open(cfg)),
        )) as Arc<dyn Desktop>
    });
    let kit = cc_assistant::probe::kit(cfg, &KeyStore, model, desktop);
    for p in cc_assistant::probe::run(kit).await {
        let mark = if p.result.is_ok() { "✓" } else { "✗" };
        println!("  {mark} {}", p.line());
    }
    Ok(())
}
