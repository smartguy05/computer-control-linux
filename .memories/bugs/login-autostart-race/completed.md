# login-autostart-race: Completed

> Startup at login: app/src/daemon.rs, desktop/src/shell/overlay.rs, ui/src/tray.rs, desktop/src/portal/global_shortcuts.rs, app/src/ipc.rs, core/src/retry.rs.

- 2026-12-18: `cc_core::retry::until_ok` (tests in `core/src/retry.rs`). Used by `Overlay::connect_within` (10 s in `daemon::run` when `Overlay::installed()`), `cc_ui::tray::spawn` (6 tries, 3 s apart, no longer awaited by the daemon) and `global_shortcuts::listen` (4 tries, 20 s apart).
- 2026-12-18: a second `cclinux run` sends `show` to the running one and exits 0; with `--hidden` it does nothing. Regression test: `ipc::tests::a_second_start_shows_the_running_one`. `overlay::tests::finds_the_extension_in_any_data_dir` covers `installed`.
