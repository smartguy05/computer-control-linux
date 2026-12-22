# settings-window: Notes

> The shared settings description, file edits and form; the Linux GTK window renders it.

- Shared (cc-core `settings`): `schema` (Entry, Kind, Section, NOT_SHOWN), `read` (value, Source,
  problem, over_profile), `edit::apply` (toml_edit; ccwin's `setup/edit.rs` rules), `write::save`
  (validated, backup `config.toml.YYYYMMDD-HHMMSS.bak`, newest 5 kept, atomic, refuses a file changed
  since it was read), `form::Form` (what both windows drive), `apply::decide` (Nothing / Restart / Ask),
  `keys` (Secret, Keys: never a value), `guard::is_private_path`.
- cc-assistant `settings`: `SecretKeys` (Keys over Secrets: new `Secrets::store`/`remove`, refused by
  default), `Activity` (Busy from UiEvents). Session: `UiCommand::Settings` -> `UiEvent::Settings`;
  `UiCommand::Restart` ends `run_restartable` with `Ended::Restart(Channels)` (turns stopped, waiting
  steps skipped, UI channel left open).
- Privacy (cc-core `privacy::own`): own windows refused for input (`own window:`), hidden while
  `Policy::private_window()` lives.
- Today (before this phase) nothing kept the model's input off cclinux's own GTK panel, and the panel
  was in screenshots like any window.
