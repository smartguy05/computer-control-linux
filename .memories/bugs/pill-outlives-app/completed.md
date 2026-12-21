# pill-outlives-app: Completed

> Overlay lifetime: desktop/src/shell/presence.rs, app/src/daemon.rs, extension/…/extension.js, pill.js, dbus.js.

- 2026-12-21: verified in a capped headless shell (`systemd-run --user --scope -p MemoryMax=2G`): `SetState listening` → pill visible; owner drops the name → hidden after 0.6 s, no JS errors.
