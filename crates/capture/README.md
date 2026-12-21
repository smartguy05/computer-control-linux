# cc-capture

Platform-neutral screen and input helpers, shared by the desktop crates: `cc-desktop` (GNOME/Wayland) today,
and the Windows desktop crate later. Pure code (pixels and numbers in, pixels and numbers out) with no platform
I/O. It depends only on `cc-core`, `image` and `resvg`, and must also build on Windows (CI job `windows`).

- `geometry.rs`: `LogicalRect`, fraction ↔ pixel mapping (`fit`), crop, resize and JPEG encoding (`prepare`,
  `prepare_image`).
- `layout.rs`: which monitor a point is on, the monitors in the model's order, and which part of the desktop a
  capture showed (`SharedStream`, `to_global`, `locate`, `bounds`, `ordered`, `pick`, `describe`, `fraction_of`).
- `frame.rs`: raw 32-bit frames (`Frame`, `PixelFormat`) and composing several monitors into one image (`compose`).
- `redact.rs`: blurs and labels hidden apps before the picture is scaled and encoded (`to_pixels`, `redact`).
- `entry.rs`: the type-or-paste rule (`TYPE_MAX`, `Entry`, `plan_entry`, `normalize`, `paste_chord`).
  `is_terminal` lists Linux terminal app ids (they paste with Ctrl+Shift+V). Windows will add its own ids later.

`cc-desktop` re-exports these modules at their old paths (`cc_desktop::geometry`, `cc_desktop::layout`,
`cc_desktop::capture::{frame, redact}`, `cc_desktop::input::entry`), so existing imports keep working.

Test: `cargo test -p cc-capture` (unit tests, plus `tests/api.rs`, which uses the public API without
`cc-desktop`). Check Windows with `cargo check -p cc-capture --target x86_64-pc-windows-msvc`.
