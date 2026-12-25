# stop-keeps-showing: Completed

> One Stop: assistant/src/{session/commands.rs,session/stop.rs,voice/,overlay/}, core/src/session/{input,toolbox}.rs, app/src/{daemon,ipc}.rs, ui/src/tray.rs.

- 2026-12-23: diagnosis, API and failing tests.
- 2026-12-23: implemented. `voice/stopping.rs` (`until_stopped` around wake check, command, follow-up, carry-on and the Talk key; `unless_stopped` around the submit, under the lock the Stop counts in), `session/stop.rs` (`Stopper`: voice, turn, cards, `UiEvent::Stopped`, tone, one log line), `session/begun.rs` (nothing a stopped turn still sends is said or learnt), `overlay/bridge/showing.rs` (`snapshot`; a stopped turn's events and late cards ignored), `core/session/stopped.rs` (`Turn::unless_stopped`: the pause before a step, a tool; no card after a Stop). A bare "stop" with nothing running is a Stop. Docs: ARCHITECTURE "Stop", EYES_FREE, ACTIONS, TROUBLESHOOTING.
- 2026-12-23: lines are handed to the voice in their events' order (`session/events.rs` `say`): two spawned tasks could swap them (`session_place_back` failed once by it).
- 2026-12-23: review fixes. After a Stop the memory's line, "another way" and a report's offer are not said; "still running" is said once per task and opens no follow-up window (`Voice::inform`); a waiting chosen task leaves the count at once; "stop" said while the foreground works and a background step asks is the foreground's; `Agent::reveal` and `cleared` end with the turn; a dropped `Card` takes itself down (`confirm/board.rs`). Tests: `session_stop_late.rs`, `stop_races.rs`, `confirm/tests.rs`.
