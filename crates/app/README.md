# cclinux (binary)

The Linux binary: the command line, the daemon and the platform pieces. This is the only crate that
depends on every other crate. The assistant itself (voice, wiring, background tasks, memory learning,
the schedule, the overlay mapping) is `cc-assistant` (`crates/assistant`); this crate imports it and
re-exports nothing.

- `cli.rs`: `run | ask | say | toggle | talk | stop | doctor | wakeword | back | memory | schedule | key |
  config`, plus global `--demo` and `-v`.
- `daemon.rs`: GTK on the main thread and Tokio in the background. Registers the portal app id, connects
  the overlay, starts the IPC socket, the GlobalShortcuts portal (as `cc_assistant::Request`s) and the tray,
  and spawns `cc_assistant::session::run`, which owns the event fan-out and the command loop.
- `host.rs`: the platform pieces for `cc_assistant::Parts::new`: the Wayland check and `WaylandDesktop`,
  GNOME's launcher and file index, the keys (`secrets::KeyStore`) and the hidden-apps policy. The desktop
  exists only on Wayland.
- `back/`: building the back desk, `back/adapters.rs` (its lifecycle and peek view behind cc-assistant's
  `BackDeskLife` and `PeekSource`), and the `back` and `ask --background` commands (the latter calls
  `cc_assistant::background::ask`).
- `overlay/mod.rs`: the GNOME Shell overlay as cc-assistant's `OverlaySink` over D-Bus, `caps(version)`,
  `sink` (for the session's `Shell`) and its signals as commands. The mapping itself is `cc_assistant::overlay`.
- `notify.rs`: `notify-send` as the `Notifier` when the overlay has no cards.
- `wakeword.rs`: recording and testing the wake word.
- `ipc.rs`: Unix socket `$XDG_RUNTIME_DIR/cclinux.sock`, one line per command, parsed into
  `cc_assistant::Request` (re-exported as `ipc::Request`).
- `secrets.rs`: environment variable, then keyring service `cclinux`; `KeyStore` is the assistant's
  `Secrets`. `key set` reads the key from stdin.
- `doctor.rs`: environment checks.

Errors here use `anyhow`.
