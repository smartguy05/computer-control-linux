# settings-window: Gotchas

> Surprises and unverified behaviour.

- **Unverified**: the GTK window was never opened here (the owner's own cclinux runs on this desktop);
  only its pure logic is tested.
- Decimal settings are f32 in `Config`: read them from the TOML text (0.9, not 0.8999999761581421).
- `control.confirm` is None by default: its value in effect comes from `confirm_policy()`, and a file
  with only `confirm_each_step` counts as the file's.
