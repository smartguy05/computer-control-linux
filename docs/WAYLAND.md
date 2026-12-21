# Wayland and GNOME

Wayland gives apps no global screen or input access. Everything goes through **XDG desktop
portals** (`xdg-desktop-portal-gnome`), called with [ashpd](https://crates.io/crates/ashpd).

| need | portal | code | consent |
|---|---|---|---|
| screenshot | the `ScreenCast` streams of the session below, read from PipeWire (silent) | `desktop/src/capture/` | same dialog as mouse and keyboard |
| screenshot, fallback | `org.freedesktop.portal.Screenshot` (non-interactive; flashes and plays a sound) | `desktop/src/portal/screenshot.rs` | GNOME asks once ("Allow cclinux to take screenshots?"), then remembers it in the permission store |
| mouse and keyboard | `RemoteDesktop` + `ScreenCast` (for absolute pointer coordinates) | `desktop/src/portal/remote_desktop.rs` | dialog once; a restore token in `~/.local/share/cclinux/remote-desktop.token` (PersistMode `ExplicitlyRevoked`) skips it later |
| global hotkeys | `GlobalShortcuts` (GNOME 48+) | `desktop/src/portal/global_shortcuts.rs` | GNOME shows a dialog to confirm or rebind the shortcuts |
| monitor layout | `org.gnome.Mutter.DisplayConfig.GetCurrentState` (D-Bus) | `desktop/src/display.rs` | none |
| open apps and files | `gio launch` / `gio open` | `desktop/src/apps/` | none |

## Input details
- Pointer: `NotifyPointerMotionAbsolute` on the ScreenCast stream of the target monitor. Fractions are
  mapped to stream coordinates (`geometry.rs` in cc-capture).
- Buttons: evdev codes `BTN_LEFT 0x110`, `BTN_RIGHT 0x111`, `BTN_MIDDLE 0x112`.
- Scroll: discrete axis steps of about 100 px each.
- Keys and text: `NotifyKeyboardKeysym` with X keysyms. Unicode characters use `0x01000000 + codepoint`.
- If a call fails, the session is dropped and reconnects on the next action, using the restore token.

## Multi-monitor
The RemoteDesktop dialog lets the user share one or more monitors (`set_multiple(true)`), one
ScreenCast stream each. Screenshots cover the whole desktop and are cropped to the bounding box of
the shared monitors (the whole desktop before input connects). Fractions are of that frame: the app
turns them into a global logical point and sends motion to the stream under it, in its local
coordinates (`layout.rs` in cc-capture). A point on a gap or on an unshared monitor is refused, not guessed.
To change which monitors are shared, delete the restore token and run `cclinux doctor --input`.

The model can look at one monitor alone with the `look` action (`Desktop::screenshot_of`): only that
stream is composed, so nothing is lost to downscaling, and the frame becomes that monitor, so clicks
still land where the model points. Monitors are counted from 1, left to right (`layout::ordered`): the
shared ones once input is connected, else all of Mutter's. `cclinux doctor --screenshot` lists them.
Marks drawn by the overlay use fractions of the whole desktop, so `WaylandDesktop::shown` reports which
part of it the last screenshot showed (`layout::fraction_of`).

GNOME can end the session by itself (after the screen locks, or from its sharing indicator). The stream
then stops and the session emits `Closed`; either marks the capture ended (`capture/fresh.rs`), so its
last frame (often black) is never reused, and the next screenshot reconnects once with the restore token
(`WaylandDesktop::cast_screenshot`).

## Window positions
A Wayland client cannot ask where other apps' windows are. Hidden apps (`docs/PRIVACY.md`) therefore
take the window list from the overlay extension (`Windows`, protocol v5: app ID, name, frame rectangle
in logical pixels, focus; top-most first), and without it no screenshot is taken while an app is marked.

## GNOME limits (by design, not bugs)
- **No always-on-top or overlay windows** for normal clients. The pill, highlights, arrows, labels, cards and floating
  pictures are therefore drawn by a GNOME Shell extension (`extension/`). Without it, the panel shows marks on
  its screenshot preview, pictures are only saved, and results and reminders come as notifications.
- A new or updated extension loads only after you **log out and back in**.
- **Focus-stealing prevention** may stop `toggle` from raising the panel. GNOME then shows an
  "is ready" notification.
- The panel itself appears in screenshots, and so do the overlay's marks and picture cards. Hide it or move it to another monitor for clean captures.
- Revoke permissions with `flatpak permission-reset dev.cclinux.Assistant` (it also works for host apps
  with that app ID) or by deleting the token file.

## App identity
The portal identifies host apps by their systemd scope or `.desktop` file. That is why
`dev.cclinux.Assistant.desktop` is installed and autostart uses an XDG autostart entry instead of a
systemd unit.

## Fallback hotkey
The talk key is Super+Alt+Space (`[ui] hotkey`; the GNOME dialog can change it). A press starts
listening with a soft tock, the recording ends when you go quiet, and a second press cancels. The
wake word is not needed and is paused meanwhile. GlobalShortcuts needs an app ID: the daemon registers
as `dev.cclinux.Assistant` (`portal::register_app`) before any portal call, so this also works when
`cclinux run` is started from a terminal. The journal says `global shortcut ready` when it is bound.

If GlobalShortcuts is not available, add a GNOME custom shortcut (Settings → Keyboard → Custom
Shortcuts) that runs `cclinux talk` (talk) or `cclinux toggle` (show or hide the panel).
