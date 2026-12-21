# pill-outlives-app: Notes

> Overlay lifetime: desktop/src/shell/presence.rs, app/src/daemon.rs, extension/…/extension.js, pill.js, dbus.js.

- Symptom (2026-12-21): after Quit from the tray the pill stayed, and its mic button did nothing (nobody listened).
- Root cause: the extension never learned that the app had gone; the pill kept its last state.
- Fix: the daemon owns `dev.cclinux.Assistant` (`presence::claim`, DO_NOT_QUEUE, its own connection, held for the daemon's life). `extension.js` watches it (`Gio.bus_watch_name`) and on vanish `_onAppGone` releases Esc, destroys cards and images, clears annotations and calls `Pill.reset()`. Contract noted in `dbus.js`; protocol stays v6.
