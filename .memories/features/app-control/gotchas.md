# app-control: Gotchas

> Launching and opening: crates/desktop/src/apps/*, crates/tools/src/{apps.rs,drafts/}, calculator.rs.

- Snap apps live in /var/lib/snapd/desktop/applications. That path is added explicitly besides XDG_DATA_DIRS (desktop_entry.rs). Flatpak exports come through XDG_DATA_DIRS.
