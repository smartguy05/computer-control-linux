# cclinux (binary)

Wiring and the command line. This is the only crate that depends on every other crate.

- `cli.rs`: `run | ask | say | toggle | talk | stop | doctor | wakeword | back | memory | schedule | key |
  config`, plus global `--demo` and `-v`.
- `daemon.rs`: GTK on the main thread and Tokio in the background. Handles tray, hotkeys, IPC, the event
  fan-out (UI + TTS) and the command loop.
- `wiring.rs`: builds `Parts` (model, desktop, tools, settings, memory, schedule, back desk) from config, the hidden-apps policy
  shared by the desktop and the assistants, and
  adds `web_search` and `generate_image` when their keys exist. The
  desktop exists only on Wayland. The demo model gets no memory or schedule.
- `voice/`: the hands-free loop (`listen`), follow-ups (`follow_up`, `intent`), replies (`speak`), cues, the
  startup hello (`greet`), pure decisions (`gate`) and live sessions (`live`, → cc-core live bridge).
- `overlay/`: forwards `UiEvent`s to the GNOME Shell overlay. `bridge/` is the pure mapping
  (`agent.rs`: an agent's events, including shapes and pictures).
- `background/`: background tasks (`Hub`), hand-off cards and the Peek window's streams. `back.rs` is their CLI.
- `memory/`: learning from the user's words (`learn`), notes on longer tasks (`howto`), and `turns`, which puts
  a turn back together from events. See `docs/MEMORY.md`.
- `schedule/`: finds what is due (`runner`), delivers it (`deliver`) and understands "snooze" / "done" (`phrases`).
- `narrate.rs`: spoken progress lines, and the confirmation of what was scheduled.
- `wakeword.rs`: recording and testing the wake word.
- `confirm.rs`: `UiConfirmer` (overlay cards or panel) and `TerminalConfirmer` (`ask --act`). Both also
  ask "show this hidden app?" (`reveal`).
- `privacy.rs`: opens the hidden-apps `Policy`, applies the pill menu's choices and keeps the menu in step.
- `ipc.rs`: Unix socket `$XDG_RUNTIME_DIR/cclinux.sock`, one line per command.
- `secrets.rs`: keyring service `cclinux`. `key set` reads the key from stdin.
- `doctor.rs`: environment checks.

Errors here use `anyhow`.
