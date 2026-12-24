# login-autostart-race: Gotchas

> Startup at login: app/src/daemon.rs, desktop/src/shell/overlay.rs, ui/src/tray.rs, desktop/src/portal/global_shortcuts.rs, app/src/ipc.rs, core/src/retry.rs.

- **Unverified** on a real login: the fix was built and unit-tested, not yet tried by logging out and in.
- With the extension installed but disabled, startup waits the full 10 s before using the panel.
- `warm_up` is deliberately not retried: a retry after the user declined GNOME's dialog would ask again.
- The overlay is still connected only at startup. If the extension starts later than 10 s, or is reloaded, the daemon keeps using the panel until it is restarted.
- ksni watches the tray host's name itself, but only after a first registration that worked, or with `assume_sni_available(true)`. That option alone made `ui/tests/tray_bus.rs` pass in a trial (with `watcher_online`/`watcher_offline` for `online`); `watcher_online` is not called for the first registration at start.
- The bus tests start a dbus-daemon of their own, never the session's; they skip where it is not installed. `in_the_child` must only run through its parent.
