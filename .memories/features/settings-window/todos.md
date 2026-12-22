# settings-window: Todos

> crates/core/src/settings/, crates/core/src/privacy/own.rs, crates/assistant/src/settings.rs,
> crates/assistant/src/session (Settings, Restart, run_restartable), crates/ui/src/settings, crates/app/src/settings.rs

- [ ] The owner tries the window (docs/TROUBLESHOOTING.md › Settings window); record results here.
- [ ] Windows (ccwin, the other repo): render the same `Form` in a native Win32 window; see notes.md
      "What the Windows binary must implement".
- [ ] Maybe: apply some settings without a restart (`Applies::Now`), e.g. the speech rate.
- [ ] Maybe: a standalone `cclinux settings` window could tell a concurrent `cclinux ask` it is open
      (today only the running assistant's own policy knows).
- [ ] Maybe: a desktop-entry action "Settings" (left out: the `open_app` tool launches desktop entries,
      and whether it can reach an action was not checked).
