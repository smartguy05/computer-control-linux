# privacy: Plans

> Hidden ("sensitive") apps: crates/core/src/privacy, session/hide.rs; desktop/src/shell/shield.rs, wayland.rs; capture/src/redact.rs (cc-capture); assistant/src/privacy.rs, confirm.rs; extension privacy.js. User docs: docs/PRIVACY.md.

- Blur notification banners of hidden apps (the extension knows the banner's source app).
- Blur everything while the overview or Alt+Tab is open and a hidden app is running.
- Window-title patterns, for a sensitive site in a normal browser (the user chose whole apps for now).
- `cclinux sensitive add|remove|list|allow` on the command line.
- Let window-management keys through when a hidden app has focus.
