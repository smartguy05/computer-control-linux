# wayland-portals: Notes

> XDG portal plumbing: crates/desktop/src/portal/*, ashpd 0.14.

- ashpd features used: screenshot, screencast, remote_desktop, global_shortcuts, open_uri.
- PersistMode::ExplicitlyRevoked, with the token in ~/.local/share/cclinux/remote-desktop.token.
- The portal identifies host apps through the .desktop file / app ID dev.cclinux.Assistant, which is why autostart is an XDG .desktop file and not a systemd unit.
