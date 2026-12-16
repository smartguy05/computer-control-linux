# cclinux (binary)

Wiring and the command line. This is the only crate that depends on every other crate.

- `cli.rs`: `run | ask | toggle | talk | stop | doctor | key | config`, plus global `--demo` and `-v`.
- `daemon.rs`: GTK on the main thread and Tokio in the background. Handles tray, hotkeys, IPC, the event
  fan-out (UI + TTS) and the command loop.
- `wiring.rs`: builds `Parts` (model, desktop, tools, settings) from config. The desktop exists only on Wayland.
- `voice.rs`: pipeline listen/speak and the live session loop (`live_call` → cc-core live bridge).
- `confirm.rs`: `UiConfirmer` (panel) and `TerminalConfirmer` (`ask --act`).
- `ipc.rs`: Unix socket `$XDG_RUNTIME_DIR/cclinux.sock`, one line per command.
- `secrets.rs`: keyring service `cclinux`. `key set` reads the key from stdin.
- `doctor.rs`: environment checks.

Errors here use `anyhow`.
