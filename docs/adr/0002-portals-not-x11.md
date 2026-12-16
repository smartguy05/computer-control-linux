# ADR 0002: XDG portals instead of X11 or uinput

**Status**: accepted (2026-12)

**Context.** Ubuntu 26.04 runs GNOME on Wayland by default. XTest and xdotool don't work there. uinput
(ydotool) needs root or a udev rule and has no notion of screen coordinates.

**Decision.** Use the Screenshot, RemoteDesktop+ScreenCast and GlobalShortcuts portals, with
Mutter DisplayConfig for the monitor layout. Keep the restore token so consent happens once.

**Consequences.** The user grants consent through GNOME's own dialogs, which is safer. It works without
root. There are no overlay windows, so highlights appear only in the panel preview. A ydotool fallback
is planned for systems without RemoteDesktop.
