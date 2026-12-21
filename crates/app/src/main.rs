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
    // First, before anything asks for a folder or a name.
    cc_core::app::set(cc_core::app::AppId::CCLINUX)?;
    let app = cc_core::app::current();
    let args = cli::Args::parse();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env(app.env_var("LOG")).unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new(if args.verbose { "debug" } else { "info" })
            }),
        )
        .with_writer(std::io::stderr)
        .init();
    cc_providers::init_tls();
    cli::dispatch(args)
}
