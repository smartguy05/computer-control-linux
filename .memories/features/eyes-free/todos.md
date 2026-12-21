# Eyes-free: open work

- [ ] A session test for "Still working on it." (needs a slow mock model or a `Parts::patience` seam;
  only the paused-clock tests in `voice/still.rs` cover it now).
- [ ] A session test that a report question holds back spoken adjustments (relies on reports taking
  the shared `Floor`; only the approval case is tested).
- [ ] A test that under `pace = "guided"` the announcement and the pause do not add up (by design the
  announcement is spawned and the agent does not wait for it).
- [ ] cclinux: read `ui.big_key` (press to talk, press-to-no, hold to stop) and `ui.stop_hotkey` from the
  config in the GlobalShortcuts portal (it suggests `<Super><Alt>Escape` today).
- [ ] Try the profile by ear on a real desktop (tones, pacing of step lines, the OpenAI voice's pace words).
- [ ] Barge-in keyword detection when the OS gives no echo cancellation (later phase; spec §4.4).
