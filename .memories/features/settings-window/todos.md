# settings-window: Todos

> crates/core/src/settings/, crates/core/src/privacy/own.rs, crates/assistant/src/settings.rs,
> crates/assistant/src/session (Settings, Restart, run_restartable), crates/ui (the GTK window), crates/app

- [ ] Make the red tests pass (TDD red committed 2026-12-22): cc-core `tests/settings_*.rs`,
      cc-assistant `tests/{session_settings,settings_keys,settings_activity}.rs`,
      cc-tools `tests/open_app.rs::never_opens_the_config_folder_on_either_desktop`,
      cclinux `ipc::tests::the_settings_command_asks_for_the_settings_window`.
      Every stub says `todo!("settings: …")`.
- [ ] Fill `schema/entries.rs` (every key) and `schema/hidden.rs` (profile, control.confirm_each_step, …).
- [ ] `WaylandDesktop`/`Shield`: use `privacy::check_point`/`check_keys` and `Policy::input_needs_list`
      (Try: ask the extension when it is there; Must: refuse without a list). The host names the own app
      (`Policy::with_own_app(cc_ui::APP_ID)`); the window holds `Policy::private_window()` while open.
- [ ] `open` tool: refuse `settings::guard::is_private_path` targets (message mentions "settings").
- [ ] GTK window in cc-ui from `Form`; tray "Settings…", panel button, `cclinux settings`
      (ipc line `settings`; standalone window when no assistant runs); one window at a time.
- [ ] Daemon: loop over `session::run_restartable`, reload config + `Parts` on `Ended::Restart`.
- [ ] `KeyStore`: implement `Secrets::store`/`remove` (keyring), environment-set keys say so.
- [ ] Docs: README, docs/SETTINGS.md, docs/ARCHITECTURE.md, CLAUDE.md crate map.
