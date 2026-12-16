# cc-desktop

Implements `cc_core::traits::Desktop` for GNOME on Wayland (`WaylandDesktop`). See `docs/WAYLAND.md`.

- `portal/screenshot.rs`: Screenshot portal. The temp file is deleted after reading.
- `portal/remote_desktop.rs`: `InputSession` (RemoteDesktop + ScreenCast): pointer, buttons, scroll, keysyms.
- `portal/global_shortcuts.rs`: toggle (`<Super><Alt>space`) and stop (`<Super><Alt>Escape`).
- `portal/tokens.rs`: restore token persistence.
- `display.rs`: Mutter DisplayConfig monitor layout and crop selection.
- `geometry.rs`: fraction ↔ pixel mapping, crop, resize and JPEG encoding.
- `input/keysym.rs`: `Key`/`Modifier`/char → X keysym, buttons → evdev codes.
- `apps/`: `.desktop` entry parsing, fuzzy app matching, `gio launch` / `gio open`.

Unit tests cover the pure parts (geometry, display parsing, keysyms, desktop entries). Portals need a
real GNOME session: run `cclinux doctor --screenshot --input`.
