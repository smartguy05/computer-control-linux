# stop-keeps-showing: Todos

> One Stop: assistant/src/{session/commands.rs,session/stop.rs,voice/,overlay/}, core/src/session/{input,toolbox}.rs, app/src/{daemon,ipc}.rs, ui/src/tray.rs.

- [ ] Implement; red tests: core `stop_races`; assistant `voice/stop_tests.rs`, `own_tests.rs` (one), `session/stop.rs`, `overlay/background.rs` (one), `overlay_stop`, `session_stop`, `session_stop_log`; `signals_become_commands`, `daemon`, `ipc`, ui `tray`.
- [ ] No test holds it: a `Reply` (or a narration) sent just before the Stop and taken by `events::fan_out` just after it is spoken, since the line reads the speech generation only then. Drop foreground lines of turns begun before the Stop.
- [ ] No test holds it: the panel (GTK) on `UiEvent::Stopped` shows `stopped_status`; its `Finished` arm then sets "", which also wipes the background words.
- [ ] The panel's stop button (`ui/src/panel/input.rs`) sends `StopFrom(Button)`.
- [ ] docs: EYES_FREE.md, TROUBLESHOOTING.md, ARCHITECTURE.md, ACTIONS.md.
- [ ] **ccwin, when its shared rev moves past this** (neither enum is `#[non_exhaustive]`):
  - `transcript.rs`: an arm for `UiEvent::Stopped(_)`; its viewer's status shows `overlay::stopped_status`.
  - `daemon/run.rs`: `Shell` has a new field, `link: None` (its overlay is in its own process and never goes).
  - `UiCommand::StopFrom(source)` in place of `StopAll`: `hotkeys.rs` and `bigkey.rs` (held) `Shortcut`, `overlay.rs` `Button`, `tray.rs` `Tray`, `ipc/protocol.rs` `Pipe` (and its tests). `StopAll` still works and is logged as "unsaid".
  - Its overlay must take a repeated full state: `Dismiss(0)` leaves background cards and hand-offs, `Caption(user, "")` clears an opened transcript, `Background(0, "")` hides the chip.
  - The rest (listening, late events, the log line, the steps) comes with the shared crates.
