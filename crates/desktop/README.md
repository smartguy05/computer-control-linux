# cc-desktop

Implements `cc_core::traits::Desktop` for GNOME on Wayland (`WaylandDesktop`). See `docs/WAYLAND.md`.

- `capture/`: silent screenshots from the ScreenCast session's PipeWire streams (`stream.rs`), put together
  from all monitors, or one (`frame.rs`). `redact.rs` blurs and labels hidden apps before the picture is
  scaled and encoded.
- `portal/screenshot.rs`: Screenshot portal, the fallback (it flashes). The temp file is deleted after reading.
- `portal/remote_desktop.rs`: `InputSession` (RemoteDesktop + ScreenCast): pointer, buttons, scroll, keysyms.
- `portal/global_shortcuts.rs`: toggle (`<Super><Alt>space`) and stop (`<Super><Alt>Escape`).
- `portal/tokens.rs`: restore token persistence.
- `shell/`: D-Bus client for the overlay extension (`overlay.rs`), bringing apps forward (`focus.rs`) and
  `shield.rs`: where the hidden apps are, from the extension's window list. It fails closed: no list, no
  screenshot and no input while an app is marked (`docs/PRIVACY.md`).
- `backdesk/`: the hidden headless desktop for background tasks (`BackDesk`, `BackDesktop`).
- `layout.rs`: which monitor a point is on, the monitors in the model's order, and which part of the desktop a
  capture showed. `display.rs`: Mutter DisplayConfig monitor layout and crop selection.
- `geometry.rs`: fraction ↔ pixel mapping, crop, resize and JPEG encoding.
- `input/keysym.rs`: `Key`/`Modifier`/char → X keysym, buttons → evdev codes.
- `apps/`: `.desktop` entry parsing, fuzzy app matching, `gio launch` / `gio open`.

Unit tests cover the pure parts (geometry, display parsing, keysyms, desktop entries, the blur). Portals need a
real GNOME session: run `cclinux doctor --screenshot --input`.
