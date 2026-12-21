# wayland-portals: Completed

> XDG portal plumbing: crates/desktop/src/portal/*, ashpd 0.14.

- 2026-12-16: Screenshot, RemoteDesktop, GlobalShortcuts and token modules
- 2026-12-16: `cclinux doctor --screenshot --input`
- 2026-12-16: Multi-monitor input. RemoteDesktop asks for several monitors (`set_multiple(true)`), one stream each; screenshots are cropped to the shared monitors' bounding box and each point goes to the stream under it (`capture/src/layout.rs` in cc-capture, tested).
