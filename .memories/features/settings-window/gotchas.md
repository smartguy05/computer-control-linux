# settings-window: Gotchas

> Surprises and unverified behaviour.

- **Unverified**: the GTK window was never opened here (the owner's own cclinux runs on this desktop);
  only its pure logic is tested. Untested by eye: layout, font size, the StackSidebar, the AlertDialogs,
  Orca reading the accessible names, the gio::spawn_blocking device lists, Ctrl+S.
- **Unverified**: the restart in place (`exec` of `/proc/self/exe` with the same arguments) on a real
  session: the pill, tray and GlobalShortcuts must come back, and the instance lock (O_CLOEXEC) must be
  free by then. It also greets again.
- **Unverified**: input refused on the panel with the extension (`ListNeed::Try` asks the extension's
  window list before every input action; without the extension each action tries to connect once and
  logs "overlay extension not running" at info).
- **Unverified**: focus and scroll kept across a page rebuild (`settings/focus.rs`, by widget names
  `setting:<key>`, `reset:<key>`, `key:<name>`, …; scroll set in an idle after the rebuild).
- **Unverified**: the cross-process lock (`cclinux-settings.lock`, flock; `instance::held` takes a
  shared lock for a moment, so `lock_soon` retries the window's own claim).
- A file line the config does not take counts as `Source::File` (with its problem), so "Back to
  default" can remove it; dirty = the value or the presence of the file's line changes.
- `control.confirm`'s edits also remove the legacy `confirm_each_step` line.
- Decimal settings are f32 in `Config`: read them from the TOML text (0.9, not 0.8999999761581421);
  `Value::shortest` and `Value::same` compare as f32.
- `control.confirm` is None by default: its value in effect comes from `confirm_policy()`, and a file
  with only `confirm_each_step` counts as the file's.
- With the overlay, Confirm/Review events never reach the GTK panel (`Bridge::panel_wants`), so the
  daemon follows `Activity` on its own tap (`daemon::follow`) before the bridge.
- Rebuilding a page while a widget's handler runs is fine, but set every control's value BEFORE
  connecting its signal, or the RefCell<Form> is borrowed twice.
- `run_restartable` leaves cycles (coordinator ↔ interceptor ↔ reminders): it ends the session's
  long-lived tasks and clears the interceptor. cclinux does not rely on it (it execs), ccwin would.
