# login-autostart-race: Todos

> Startup at login: app/src/daemon.rs, desktop/src/shell/overlay.rs, ui/src/tray.rs, desktop/src/portal/global_shortcuts.rs, app/src/ipc.rs, core/src/retry.rs.

- [ ] Log out and in with the new binary installed; expect "overlay extension v5 connected" in `journalctl --user -b | grep cclinux`.
- [ ] ccwin: its pipe has its own `status`, so cclinux's (`doctor::running::Status`) is nothing to mirror. Its tray: check that it is added again on `TaskbarCreated` (Explorer restarted).
- [ ] On the desktop: start while locked, unlock: pill and icon there; lock with a card open, unlock: the card is back.
