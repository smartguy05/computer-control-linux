# cc-desktop

Implements `cc_core::traits::Desktop` for GNOME on Wayland (`WaylandDesktop`). See `docs/WAYLAND.md`.

- `capture/`: silent screenshots from the ScreenCast session's PipeWire streams (`stream.rs`), put together
  from all monitors, or one (`capture::frame`). `capture::redact` blurs and labels hidden apps before the
  picture is scaled and encoded.
- `portal/screenshot.rs`: Screenshot portal, the fallback (it flashes). The temp file is deleted after reading.
- `portal/remote_desktop.rs`: `InputSession` (RemoteDesktop + ScreenCast): pointer, buttons, scroll, keysyms.
- `portal/global_shortcuts.rs`: toggle (`<Super><Alt>space`) and stop (`<Super><Alt>Escape`).
- `portal/tokens.rs`: restore token persistence.
- `shell/`: D-Bus client for the overlay extension (`overlay.rs`), bringing apps forward (`focus.rs`) and
  `shield.rs`: where the hidden apps are, from the extension's window list. It fails closed: no list, no
  screenshot and no input while an app is marked (`docs/PRIVACY.md`).
- `backdesk/`: the hidden headless desktop for background tasks (`BackDesk`, `BackDesktop`). `tools.rs`
  implements `cc_core::traits::BackDesk` for `BackDesktop` (Chrome with the task's profile, `gio launch|open`
  there) so `cc-tools` needs no platform crate.
- `display.rs`: Mutter DisplayConfig monitor layout and crop selection.
- `input/keysym.rs`: `Key`/`Modifier`/char → X keysym, buttons → evdev codes. `input/mod.rs`: chords and typing.
- Moved to `cc-capture` (`crates/capture`), re-exported here at the old paths so existing imports still work:
  `geometry` (fraction ↔ pixel mapping, crop, resize, JPEG), `layout` (which monitor a point is on, the
  monitors in the model's order), `capture::frame` (composing monitors), `capture::redact` (the hidden-app
  blur) and `input::entry` (type or paste). Their unit tests live there too.
- `apps/`: `.desktop` entry parsing, `gio launch` / `gio open`, and `Launcher` (`launcher.rs`), the
  `cc_core::traits::AppLauncher` for GNOME (raising windows through `shell/focus.rs`). Matching uses
  `cc_core::app_match` (`find_best` here delegates to it).
- `files.rs`: `LocalSearch`, the `cc_core::traits::FileIndex` over GNOME's `localsearch` (empty when missing).

Unit tests cover the pure parts (display parsing, keysyms, desktop entries); `tests/old_paths.rs` checks the
re-exported paths are the cc-capture types. Portals need a
real GNOME session: run `cclinux doctor --screenshot --input`.
