# settings-window: Notes

> The shared settings description, file edits and form; the Linux GTK window renders it.

- Shared (cc-core `settings`): `schema` (Entry, Kind, Section, NOT_SHOWN; entries/ by section, all
  `Applies::Restart` today), `read` (value, Source, problem, over_profile; key by key: one bad line does
  not stop the rest), `edit::apply` (toml_edit; ccwin's `setup/edit.rs` rules; `edited` = without the
  last whole-file check, for the form's preview), `write::save` (validated, refuses a file changed since
  read, backup `config.toml.YYYYMMDD-HHMMSS.bak`, newest 5 kept, temp file + rename), `form::Form`,
  `apply::decide` / `question` / `status`, `keys` (Secret, Keys, KEYS, key_name), `guard::is_private_path`.
- The form previews with `edit::edited` + `read` after every change (`Form::now`); dirty = typed text
  that does not fit, a value other than the file's, or "back to default" over a line the file has.
- cc-assistant `settings`: `SecretKeys` (Keys over Secrets: `Secrets::store`/`remove`, refused by
  default), `Activity`. Session: `UiCommand::Settings` -> `UiEvent::Settings`; `UiCommand::Restart`
  ends `run_restartable` with `Ended::Restart(Channels)`; plain `run` only says "next start".
- cclinux: the daemon builds the host first (its Policy names `cc_ui::panel::APP_ID` as the own app),
  passes `SettingsHost` to `cc_ui::run`; after `Ended::Restart` it closes the UI channel, `daemon::run`
  returns `Exit::Restart` and `cli` execs itself. `cclinux settings` is handled before the config is
  read (the window is how a bad line gets fixed).
- Before this phase nothing kept the model's input off cclinux's own GTK panel, and the panel was in
  screenshots like any window. Now: input refused when the window list can be had; hidden while the
  settings window is open.

## What the Windows binary (ccwin) must implement
- A `Keys` store: `Secrets::store`/`remove` on its KeyStore (Credential Manager), then
  `cc_assistant::settings::SecretKeys`.
- Device lists for `Form::set_devices` (WASAPI names through cc-audio).
- The window itself (native Win32, a `ccwin.*` class on a ccwin thread) rendering `Form::sections`,
  `Form::profile`, `Form::keys`; opened from the tray, a button and `ccwin settings` (a pipe line that
  sends `UiCommand::Settings`); one at a time.
- Keeping it out of captures: `WDA_EXCLUDEFROMCAPTURE` on the window (and/or hold
  `Policy::private_window()` while open; name its own app with `Policy::with_own_app`), and a
  cross-process "open" marker for `Policy::with_open_elsewhere` (a named mutex or lock file) so a
  one-shot `ccwin ask` hides it too; `SettingsHost`-like `claim` for one window at a time.
- `Secrets::in_environment` on its KeyStore (CCWIN_* variables win over Credential Manager).
- A start check after Save: `cc_assistant::settings::can_start` then `apply::checked`.
- Its guard already refuses input on `ccwin.*` windows (`ccwin window:`).
- After Save: `apply::decide` with an `Activity` fed from every UiEvent, then `UiCommand::Restart`
  with `run_restartable` (or a relaunch through its quit/start path).
- Handle the new `UiCommand::Settings`/`Restart` and `UiEvent::Settings` in its exhaustive matches.
- Then delete from `crates/app/src/setup/edit.rs`: `config_text`, `backup_path`, `remove_keys`,
  `resolved`, `table_in`, `plain`, `edit_value` (use `settings::edit::apply`, `write::backup_path`,
  `write::save`); `profile_overrides` / `default_overrides` become `Reading::get(..).over_profile` plus
  a comparison with the plain default.
