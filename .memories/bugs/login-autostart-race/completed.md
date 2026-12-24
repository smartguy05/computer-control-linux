# login-autostart-race: Completed

> Startup at login: app/src/daemon.rs, desktop/src/shell/overlay.rs, ui/src/tray.rs, desktop/src/portal/global_shortcuts.rs, app/src/ipc.rs, core/src/retry.rs.

- 2026-12-18: `cc_core::retry::until_ok` (tests in `core/src/retry.rs`). Used by `Overlay::connect_within` (10 s in `daemon::run` when `Overlay::installed()`), `cc_ui::tray::spawn` (6 tries, 3 s apart, no longer awaited by the daemon) and `global_shortcuts::listen` (4 tries, 20 s apart).
- 2026-12-18: a second `cclinux run` sends `show` to the running one and exits 0; with `--hidden` it does nothing. Regression test: `ipc::tests::a_second_start_shows_the_running_one`. `overlay::tests::finds_the_extension_in_any_data_dir` covers `installed`.
- 2026-12-23: the overlay and the tray come whenever the shell offers them: `shell::watch::owners` (`NameOwnerChanged`) → `overlay::keep` → `OverlayLink` → `forward_linked`; the signals are subscribed again each time; the session and the notifier ask `Shell::link` when needed. `ui/tray.rs` waits for a tray host with ksni's own watch (`assume_sni_available`), plus one more look after 3 s. `status` on the socket and doctor's "Running assistant". A review in the panel has no countdown while an overlay that was there is away.
