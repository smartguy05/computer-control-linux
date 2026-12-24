# stop-keeps-showing: Gotchas

> One Stop: assistant/src/{session/commands.rs,session/stop.rs,voice/,overlay/}, core/src/session/{input,toolbox}.rs, app/src/{daemon,ipc}.rs, ui/src/tray.rs.

- `Floor::stops()` already tells of every `Voice::stop`. Racing the three listening calls with it made all of `voice/` pass in a trial (2026-12-23, not kept): enough, no new signal needed.
- `UiEvent::Stopped` comes by another way than the turn's events (command loop, not the fan-out), so events of the stopped turn arrive after it.
- The `stopped` tone already tells him by ear (`voice.state_cues`, on in the eyes-free profile): nothing new is said.
- The Stop *key* on a task the assistant just chose says no line of its own on this branch (the tone and "Stopped."); "Okay, I stopped that." answers "never mind" and "stop" said.
- `unless_stopped` holds the Stop's lock while it submits, and the interceptor runs in it: never call `Voice::stop` or `Voice::stops` from the interceptor (it would hang). It sends `StopFrom(Voice)` on the command channel.
- A desktop call already begun is not cut (a paste, typed characters): a key could stay down. So a Stop during a short typed text lets it finish.
- The Talk key's task is aborted, not only signalled: a Stop just after the press would come before it listens for the signal.
- `UiConfirmer::answer` and `stop_all` now send `DismissCard` for each card (one test expected none).
- "Stop" said over (or cutting off) a foreground *answer* while a background step asks, with no turn running, still answers that step: speech alone cannot tell the two apart (the step's own question is speech too). The Stop key is always the foreground's.
- **Unverified** on the real desktop.
