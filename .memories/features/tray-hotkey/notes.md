# tray-hotkey: Notes

> Tray (crates/ui/src/tray.rs, ksni) and global shortcuts (desktop/src/portal/global_shortcuts.rs), IPC (app/src/ipc.rs).

- Shortcuts: toggle <Super><Alt>space, stop <Super><Alt>Escape.
- The tray needs the AppIndicator extension on GNOME. Without it the app still runs.
- IPC lines: toggle, talk, stop, show, quit, `ask …` over $XDG_RUNTIME_DIR/cclinux.sock.
