# cc-ui

GTK4 panel, Peek window and StatusNotifier tray. With the overlay extension, the panel is a history window. It knows nothing about models or portals. It only exchanges
`UiEvent` (in) and `UiCommand` (out) over async-channel. Those types and the peek types live in
`cc-assistant` and are re-exported here at their old paths.

- `panel/window.rs`: window, CSS and event dispatch. `panel/mod.rs` has `run(events, commands, show)`.
- `panel/transcript.rs`: chat bubbles per worker. `panel/input.rs`: entry, mic and stop buttons.
- `panel/step_confirm.rs`: Run/Skip/Stop bar (Enter = Run, Escape = Skip).
- `panel/preview.rs`: the latest screenshot, with the marks drawn on it (rectangle, arrows, labels, points).
- `peek.rs`: the live view of the back desk, with take-over (the GTK window and `to_frame`).
- `tray.rs`: ksni tray (non-fatal if there is no host). `style.css`: standard GTK named colours only.

Run it with `cargo run -p cclinux -- --demo run`.
