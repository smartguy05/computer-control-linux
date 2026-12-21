# Eyes-free: open work

- [ ] A session test for "Still working on it." (needs a slow mock model or a `Parts::patience` seam;
  the paused-clock tests in `voice/still.rs` and `voice/working_tests.rs` cover it now).
- [ ] A session test for the stronger-model offer kept open by "say that again" (needs a strong model
  in the test session; `session/retry.rs` unit tests cover `Taken::Again`).
- [ ] A test with a speaker fake: the working tone after a queued `heard` tone (`Speaker` is a
  concrete device; the check now reads only `talking`).
- [ ] A session test that a report question holds back spoken adjustments (relies on reports taking
  the shared `Floor`; only the approval case is tested).
- [ ] cclinux: read `ui.big_key` (press to talk, press-to-no, hold to stop). `ui.stop_hotkey` is
  suggested to the GlobalShortcuts portal (`global_shortcuts::stop_trigger`, empty = `<Super><Alt>Escape`).
- [ ] Try the profile by ear on a real desktop (tones, pacing of step lines, the OpenAI voice's pace words).
- [ ] Barge-in keyword detection when the OS gives no echo cancellation (later phase; spec §4.4).
