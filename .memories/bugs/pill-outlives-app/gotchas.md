# pill-outlives-app: Gotchas

> Overlay lifetime: desktop/src/shell/presence.rs, app/src/daemon.rs, extension/…/extension.js, pill.js, dbus.js.

- GTK uses the same app id with NON_UNIQUE, so it does not take the bus name; if that flag ever changes, the names collide.
- The vanish callback also fires once at enable when the app is not running: harmless (reset of an empty pill).
