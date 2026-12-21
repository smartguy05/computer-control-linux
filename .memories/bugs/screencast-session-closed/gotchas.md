# screencast-session-closed: Gotchas

> Silent capture: desktop/src/capture/{stream,fresh}.rs, portal/remote_desktop.rs, wayland.rs.

- The session path comes from ashpd's `Serialize` impl (it serializes as its object path): `serde_json::to_value(session)`.
- **Unverified**: which signal GNOME 50 actually sends on lock (stream state or session Closed); both are handled.
