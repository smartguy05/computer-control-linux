# stop-keeps-showing: Todos

> One Stop: assistant/src/{session/commands.rs,session/stop.rs,voice/,overlay/}, core/src/session/{input,toolbox}.rs, app/src/{daemon,ipc}.rs, ui/src/tray.rs.

- [ ] On the desktop: Stop during a follow-up, while it thinks, with a card open, and with a background task running: the pill rests at once, `journalctl --user -b | grep "stop ("` has one line each.
- [ ] The Stop *key* on a task the assistant just chose gives the tone and "Stopped.", not "Okay, I stopped that." as "never mind" does. Ask the owner whether it should.
- [ ] No test holds the panel's (GTK) status line after a Stop (`ui/src/panel/window.rs`).
- [ ] Extension, when it is next reinstalled anyway: `pill.js` `_addTranscript` should clear an *opened* transcript for empty words (it returns early).
- [ ] **ccwin, when its shared rev moves past this** (neither enum is `#[non_exhaustive]`):
  - `transcript.rs`: an arm for `UiEvent::Stopped(_)`; its viewer's status shows `overlay::stopped_status`.
  - `daemon/run.rs`: `Shell` has a new field, `link: None` (its overlay is in its own process and never goes).
  - `UiCommand::StopFrom(source)` in place of `StopAll`: `hotkeys.rs` and `bigkey.rs` (held) `Shortcut`, `overlay.rs` `Button`, `tray.rs` `Tray`, `ipc/protocol.rs` `Pipe` (and its tests). `StopAll` still works and is logged as "unsaid".
  - Its overlay must take a repeated full state: `Dismiss(0)` leaves background cards and hand-offs, `Caption(user, "")` clears an opened transcript, `Background(0, "")` hides the chip.
  - `Notifier` has a new `wanted()` with a default (nothing to do). A session with `link: None` uses `overlay` and `caps` as before.
  - `DismissCard` now comes for every answered card, also one its own window already took down: it must be harmless. `Bridge` sends nothing for a stopped turn's `Finished`.
  - Its viewer: on `Stopped` rest the status line and ignore the stopped turns' `Status` until the next `Started`; "Stopped." after it must not hide the background words (as `ui/src/panel/window.rs`).
  - Its `forward` needs no `forward_linked`. If its overlay can restart one day, use `OverlayLink`.
  - A foreground review of 0 seconds now comes as `ask`, not `review(.., 0)`. Its own overlay must never run a step for 0 seconds either.
  - Its `updater`, tray and hotkeys need nothing for the 2026-12-23 review fixes: they are in the shared crates. If it ever uses `forward_linked`, the last argument is whether an overlay is expected.
  - The rest (listening, late events, the log line, the steps) comes with the shared crates.
