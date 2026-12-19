# tray-hotkey: Gotchas

> Tray (crates/ui/src/tray.rs, ksni) and global shortcuts (desktop/src/portal/global_shortcuts.rs), IPC (app/src/ipc.rs).

- Ubuntu ships gnome-shell-extension-appindicator, but it may be disabled. install.sh enables it.
- 2026-12-18: GlobalShortcuts refused with `NotAllowed: An app id is required` whenever the daemon was not in an
  `app-…-dev.cclinux.Assistant-….scope` (started from a terminal or `systemd-run sh -c`). The daemon now calls
  `cc_desktop::portal::register_app()` (ashpd `register_host_app`, Registry portal) before any portal request;
  it binds ashpd's shared connection. A changed app id may make RemoteDesktop show its dialog once.
  **Unverified on the real desktop**; look for `portals:` and `global shortcut ready` in the journal.
