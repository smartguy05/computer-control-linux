//! `cclinux doctor --timings`: the shared probes (`cc_assistant::probe`) on this
//! machine's config: speech to text per engine, local whisper cold and warm, a
//! tiny model request, the reply voice to its first audio (never played) and a
//! screenshot through the Wayland desktop. Prints one line per probe.

use cc_core::config::Config;

/// Run the probes and print what they measured.
pub async fn run(cfg: &Config) -> anyhow::Result<()> {
    let _ = cfg;
    todo!("doctor --timings")
}
