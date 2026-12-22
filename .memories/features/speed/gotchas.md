# Speed: gotchas

- **Unverified**: B5 ducking opt-out (Windows only, never run; the VM must not play audio).
- `assistant/tests/session_report_guard.rs::a_request_that_mentions_trouble_still_runs` failed once
  under a full parallel `cargo test --workspace` and passed 3 of 3 alone: timing-sensitive, pre-existing.
- Log-capture tests use `tracing::subscriber::set_default` (this thread only): keep them on a
  current-thread runtime. `assistant/tests/session_timing.rs` sets a global subscriber, so it must
  stay the only test binary doing so in its file.
- **B5 doc finding**: Microsoft's "Disabling the Default Ducking Experience" walkthrough calls
  `SetDuckingPreference(TRUE)` on the session of the app's own *render* (non-communication) stream;
  the method's Remarks only say TRUE "disables the Default Ducking Experience". Calling it on our
  Communications *capture* session (what `sys.rs` does) is what voice apps report works, but Microsoft
  does not document that case: verify on real hardware that other apps' sounds keep their volume.
- Step times reach the clock at once (`Confirmer::step_timed`), events through the fan-out channel: a
  step told before its turn's `Started` was processed is kept (`TurnClock::step`'s early buffer). A
  first step finishing before the previous turn's `Finished` was processed would be counted to it (needs
  a model reply under a millisecond: not seen outside mocks).
- The turn line is logged after the reply's first audio (or 300 ms of quiet, or 10 s): `TurnClock::ended`
  then `close` (`session/timing.rs`). Totals are measured at the fan-out, not inside the agent.
- `confirm = "never"` used to give agents `AutoConfirm`; now `wiring::NeverAsk`, which approves the same
  way and only passes `step_timed` on (its `before_input` and `reveal` are AutoConfirm's).
- A doubtful wake word no longer cuts a reply off before the check accepts it (as before); a confident
  one, or one with no check, cuts it off at once (as before).
- `RealtimeTts::warm_timed` uses `try_lock`: a reply in progress holds the socket, so warming never waits.
