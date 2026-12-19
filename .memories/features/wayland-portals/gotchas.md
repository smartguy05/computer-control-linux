# wayland-portals: Gotchas

> XDG portal plumbing: crates/desktop/src/portal/*, ashpd 0.14.

- zvariant OwnedValue/Value are deprecated aliases. Use ashpd::zbus::OwnedVariant/Variant.
- ashpd 0.14 needs rust-version 1.90 or newer. An older toolchain silently resolves 0.12.
- Portals cannot be exercised in a container. Only doctor on a real session proves them.
- A restore token saved under the old single-monitor selection restores that one monitor. Delete ~/.local/share/cclinux/remote-desktop.token and run `cclinux doctor --input` to pick several.
- Fractions are of the frame of the LAST screenshot (`WaylandDesktop.frame`). Before input connects the frame is the whole desktop, so a click on an unshared monitor is refused with an error instead of landing on the wrong screen.
- Rust 1.98 clippy flags `chunks_exact(2)` in providers/src/realtime/socket.rs (chunks_exact_to_as_chunks), so scripts/dev-check.sh fails before any other change. Unrelated to multi-monitor.
- 2026-12-16: GNOME 50's RemoteDesktop dialog can be accepted with "Allow remote interaction" switched OFF. The session then starts (screen streams work), but `devices()` is 0 and every Notify* call fails with "Session is not allowed to call NotifyPointer methods". The permission store (`busctl --user call org.freedesktop.impl.portal.PermissionStore ... Lookup ss remote-desktop <token>`) shows devices 0. `InputSession::connect` now checks `devices()`, saves only tokens that carry input, and re-asks once. `doctor --input` moves the pointer to prove input works.
- 2026-12-18: `gtk-launch dev.cclinux.Assistant` from a terminal leaves stdout/stderr on /dev/null and keeps the
  daemon in the terminal's scope, so it logs nothing and dies with that session. To restart by hand use
  `systemd-run --user --unit=cclinux-manual-$(date +%s) sh -c '"$HOME/.local/bin/cclinux" run 2>&1 | systemd-cat -t cclinux'`
  and read `journalctl --user -t cclinux`.
