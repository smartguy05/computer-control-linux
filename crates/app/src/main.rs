//! `cclinux`: an AI assistant that talks, sees your screen and works in your apps
//! on Ubuntu (GNOME, Wayland). See `README.md` and `docs/`.

mod back;
mod background;
mod cli;
mod confirm;
mod daemon;
mod doctor;
mod ipc;
mod memory;
mod narrate;
mod overlay;
mod privacy;
mod schedule;
mod secrets;
mod voice;
mod wakeword;
mod wiring;

use clap::Parser;

fn main() -> anyhow::Result<()> {
    let args = cli::Args::parse();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("CCLINUX_LOG").unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new(if args.verbose { "debug" } else { "info" })
            }),
        )
        .with_writer(std::io::stderr)
        .init();
    cc_providers::init_tls();
    cli::dispatch(args)
}
