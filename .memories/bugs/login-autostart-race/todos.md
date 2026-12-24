# login-autostart-race: Todos

> Startup at login: app/src/daemon.rs, desktop/src/shell/overlay.rs, ui/src/tray.rs, desktop/src/portal/global_shortcuts.rs, app/src/ipc.rs, core/src/retry.rs.

- [ ] Log out and in with the new binary installed; expect "overlay extension v5 connected" in `journalctl --user -b | grep cclinux`.
- [ ] Implement (red tests: assistant `overlay_link`, two in `session_stop`; app `overlay/keep_tests.rs`, `doctor/running.rs`; desktop `bus_watch`; ui `tray_bus`): `shell::watch::owners` → `overlay::keep::keep_connected` → `OverlayLink` → `forward_linked`; the signals subscribed again with each connection; the session asks `Shell::link` each time.
- [ ] `status` on cclinux's socket (`doctor::running::Status`), answered in `ipc.rs` without the session. ccwin's pipe has its own `status`: nothing to mirror. ccwin's tray: check that it is added again on `TaskbarCreated` (Explorer restarted).
- [ ] On the desktop: start while locked, unlock: pill and icon there; lock with a card open, unlock: the card is back.
