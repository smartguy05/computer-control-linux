# login-autostart-race: Notes

> Startup at login: app/src/daemon.rs, desktop/src/shell/overlay.rs, ui/src/tray.rs, desktop/src/portal/global_shortcuts.rs, app/src/ipc.rs, core/src/retry.rs.

- Symptom (2026-12-18): after logging out and in, the assistant seemed not to start and clicking the launcher did nothing.
- It had started. The journal shows `cclinux run --hidden` at 13:22:08.7, 3 s after gnome-shell (13:22:05) and before the shell had loaded its extensions (first extension activity at 13:22:10).
- Root cause: every startup connection was tried once. `Overlay::connect` (1.5 s limit) lost the race, so the daemon used the panel, which `--hidden` keeps hidden. The tray lost the same race (`org.kde.StatusNotifierWatcher` not there yet). Nothing was visible.
- The launcher's second `cclinux run` failed with "already running" in the journal only (`ipc::serve`).
- In that login xdg-desktop-portal also took 2 minutes to start for every app (its first start timed out), so `global_shortcuts::listen` failed once and the hotkey stayed off. `Desktop::warm_up` failed too, but input reconnects on the next use (`WaylandDesktop::input`).
- The systemd user manager (and session bus) survived the logout: session class `manager` from 2026-12-16 was still there with Linger=no.
- Again 2026-12-23, started while the screen was locked (GNOME turns extensions off there): "overlay extension not running", "tray icon unavailable", and neither came after the unlock. Both give up: the overlay is connected once (10 s at most), the tray tried 6 times in 15 s. `Shell::overlay`, its caps and `overlay::forward`'s sink are fixed for the whole run. `doctor` checks the extensions, never the running copy.
- The extension owns its name with each `enable()`, and `pill.js` clears itself as the app's name goes: nothing to change there.
