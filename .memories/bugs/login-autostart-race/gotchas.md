# login-autostart-race: Gotchas

> Startup at login: app/src/daemon.rs, desktop/src/shell/overlay.rs, ui/src/tray.rs, desktop/src/portal/global_shortcuts.rs, app/src/ipc.rs, core/src/retry.rs.

- **Unverified** on a real login: the fix was built and unit-tested, not yet tried by logging out and in.
- With the extension installed but disabled, startup waits the full 10 s before using the panel.
- `warm_up` is deliberately not retried: a retry after the user declined GNOME's dialog would ask again.
- Started on the lock screen with the extension installed, startup still waits the full 10 s (so its first notices are not missed at login); the pill then comes with the unlock.
- The D-Bus half of `app/overlay/mod.rs` (`run`, `connect`) has no test of its own: the watch, `keep_connected` and `forward_linked` each do.
- With the extension installed but not connected (locked, turned off) a review in the panel never counts down; only where it is not installed it does. `extension.js` `review()` makes 0 seconds 1 and runs the step: a review that waits must go out as `Ask` (`Bridge::card`), never `Review(.., 0)`.
- ksni watches the tray host's name itself, but only after a first registration that worked, or with `assume_sni_available(true)`. That option alone made `ui/tests/tray_bus.rs` pass in a trial (with `watcher_online`/`watcher_offline` for `online`); `watcher_online` is not called for the first registration at start.
- The bus tests start a dbus-daemon of their own, never the session's; they skip where it is not installed. `in_the_child` must only run through its parent.
