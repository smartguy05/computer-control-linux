# screencast-session-closed: Notes

> Silent capture: desktop/src/capture/{stream,fresh}.rs, portal/remote_desktop.rs, wayland.rs.

- Symptom (2026-12-21): the model said both monitors were black (only the pointer showed) and suggested re-granting permission.
- Root cause: at 08:19:47 GNOME closed the RemoteDesktop session (journal: portal could not stop session u8), probably after a lock or blank. Nothing noticed; `ScreenCapture::grab` kept returning the last frame, which was black.
- Fix: `Shared::ended` set by a stream going Unconnected after Streaming/Paused or Error (`fresh::stream_ended`) and by the session's `Closed` signal (`remote_desktop::watch_closed`, an owned zbus proxy on the session path, since ashpd's stream borrows the session). `fresh::pick` never hands out frames of an ended capture; `WaylandDesktop::cast_screenshot` drops the session and reconnects once (restore token, no dialog), else the portal fallback.
