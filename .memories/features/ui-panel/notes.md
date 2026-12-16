# ui-panel: Notes

> GTK4 panel: crates/ui/src/panel/*, style.css, messages.rs.

- The UI is isolated: UiEvent in, UiCommand out, over async-channel. The window uses hide_on_close.
- `run()` uses NON_UNIQUE plus app.hold(). Single-instance behaviour comes from the IPC socket, not GApplication.
- Smoke-tested under headless weston (`--renderer=pixman`): panel, IPC toggle/ask/quit, styled bubbles.
