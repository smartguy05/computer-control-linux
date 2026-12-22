# settings-window: Todos

> crates/core/src/settings/, crates/core/src/privacy/own.rs, crates/assistant/src/settings.rs,
> crates/assistant/src/session (Settings, Restart, run_restartable), crates/ui/src/settings, crates/app/src/settings.rs

- [ ] The owner tries the window (docs/TROUBLESHOOTING.md › Settings window); record results here.
- [ ] Windows (ccwin, the other repo): render the same `Form` in a native Win32 window; see notes.md
      "What the Windows binary must implement".
- [ ] Maybe: apply some settings without a restart (`Applies::Now`), e.g. the speech rate.
- [x] Every process's policy knows a settings window is open (the lock, `Policy::with_open_elsewhere`).
- [ ] Maybe: a desktop notification when a restart for new settings fails to start anyway (today
      `apply::checked` refuses the restart when the model's key is missing; other start failures are
      not foreseen).
- [ ] The panel is unprotected from the model's input without the overlay extension (no window list);
      consider guarding it another way (e.g. ignore panel input while a model input action runs).
- [ ] Maybe: a desktop-entry action "Settings" (left out: the `open_app` tool launches desktop entries,
      and whether it can reach an action was not checked).
