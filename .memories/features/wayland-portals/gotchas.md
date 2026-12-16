# wayland-portals: Gotchas

> XDG portal plumbing: crates/desktop/src/portal/*, ashpd 0.14.

- zvariant OwnedValue/Value are deprecated aliases. Use ashpd::zbus::OwnedVariant/Variant.
- ashpd 0.14 needs rust-version 1.90 or newer. An older toolchain silently resolves 0.12.
- Portals cannot be exercised in a container. Only doctor on a real session proves them.
- A restore token saved under the old single-monitor selection restores that one monitor. Delete ~/.local/share/cclinux/remote-desktop.token and run `cclinux doctor --input` to pick several.
- Fractions are of the frame of the LAST screenshot (`WaylandDesktop.frame`). Before input connects the frame is the whole desktop, so a click on an unshared monitor is refused with an error instead of landing on the wrong screen.
- Rust 1.98 clippy flags `chunks_exact(2)` in providers/src/realtime/socket.rs (chunks_exact_to_as_chunks), so scripts/dev-check.sh fails before any other change. Unrelated to multi-monitor.
