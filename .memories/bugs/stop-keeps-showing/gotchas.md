# stop-keeps-showing: Gotchas

> One Stop: assistant/src/{session/commands.rs,session/stop.rs,voice/,overlay/}, core/src/session/{input,toolbox}.rs, app/src/{daemon,ipc}.rs, ui/src/tray.rs.

- `Floor::stops()` already tells of every `Voice::stop`. Racing the three listening calls with it made all of `voice/` pass in a trial (2026-12-23, not kept): enough, no new signal needed.
- `UiEvent::Stopped` comes by another way than the turn's events (command loop, not the fan-out), so events of the stopped turn arrive after it.
- The `stopped` tone already tells him by ear (`voice.state_cues`, on in the eyes-free profile): nothing new is said.
- The Stop *key* on a task the assistant just chose says no line of its own on this branch (the tone and "Stopped."); "Okay, I stopped that." answers "never mind" and "stop" said.
