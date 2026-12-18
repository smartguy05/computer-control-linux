# login-autostart-race: Plans

> Startup at login: app/src/daemon.rs, desktop/src/shell/overlay.rs, ui/src/tray.rs, desktop/src/portal/global_shortcuts.rs, app/src/ipc.rs, core/src/retry.rs.

- Watch `NameOwnerChanged` for `dev.cclinux.Overlay` and attach or detach the overlay while running, instead of deciding once at startup.
- Find out why xdg-desktop-portal's first start timed out in that login (it was a session-wide problem, not ours).
