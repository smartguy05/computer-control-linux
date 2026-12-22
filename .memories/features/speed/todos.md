# Speed: todos

Phase P1 (timing baselines, first safe wins). The failing tests that define it were written first
(TDD red); make them pass:
- [x] A1 `cc_core::timing::TurnTiming::line` (core/tests/timing_line.rs), `Confirmer::step_timed` and
      the step line's `act` / `paced` / `review` split (core/tests/step_timing.rs),
      `cc_assistant::timing::TurnClock` (assistant/tests/turn_clock.rs), fed by the voice
      (`Voice::clock`, voice/hear.rs, voice/wake_tests.rs) and the fan-out (assistant/tests/session_timing.rs).
      Add `turn timing: ` to `report::log::SAFE_INFO`.
- [x] A2 `RealtimeTts::warm_timed` (voice connect), `cc_audio::io::start::StartClock` (speaker start).
- [x] A3 `cc_core::timing::summary` (core/tests/timing_summary.rs), `cclinux timings` (app/src/cli/timings.rs).
- [x] A4 `cc_assistant::probe` (assistant/tests/probe.rs), `cclinux doctor --timings` (app/src/doctor/timings.rs).
- [x] A5 his words out of INFO: core `step: {summary}`, voice/turn.rs, the look-alike line in
      listen.rs, follow_up.rs "not for me" (log_privacy.rs, turn.rs, wake_tests.rs).
- [x] B1 `Voice::wake_command`, `WAKE_CHECK_TIMEOUT` (voice/wake_tests.rs); hands_free calls it.
- [x] B2 Anthropic system prompt as one cached block (anthropic/request.rs tests).
- [x] B3 `http::warm`, `ChatModel::warm` (providers/tests/warm.rs), `TextToSpeech::warm` (cc-audio
      Fallback forwards to its first engine), `CONNECT_TIMEOUT`, `FIRST_AUDIO_TIMEOUT`
      (realtime/openai/tts_warm_tests.rs), `Voice::on_warm` (the session warms model + STT hosts).
- [x] B4 `cc_capture::geometry::prepare_image_async` (capture/tests/prepare_async.rs); call it from
      `desktop/src/wayland.rs` and `backdesk/desktop.rs`.
- [x] B5 `io/wasapi/duck.rs` `Ducking::decide` + `SetDuckingPreference(TRUE)` in sys.rs (unverified).

Left for later (not this phase):
- [ ] A test for the session's warm hook (`session/timing.rs::wire`): only `Voice::on_warm` is tested.
- [ ] `first token` is stamped from `ReplyDelta`, so it is missing when replies do not stream
      (`voice.stream_replies = false`) or the turn ends without a `done` answer streaming.
- [ ] B5: if ducking persists on real hardware, opt ccwin's own render session out too, or drop the
      Communications category (loses the OS echo canceller): an owner decision.
- [ ] The Windows binary: `ccwin timings`, `ccwin doctor --timings`, re-pin (see the P1 report).

Review fixes (P1, done):
- [x] The wake word check runs before anything is recorded or transcribed (privacy: no overheard
      look-alike reaches the cloud), no tock before it accepts, a rejection leaves `rx` to the detector
      (`Woke::LookAlike`), `WAKE_CHECK_TIMEOUT` 6 s from the detection (voice/wake_tests.rs).
- [x] `AppId::temp_path` is unique per call; `WhisperCli` and piper use `cc_audio::temp::TempFile`
      (removed on drop) and `kill_on_drop` (stt/whisper_tests.rs, Unix shell-script fake).
- [x] `TurnClock`: the last recording's end and its transcription count (`speech_ended` moves, clears
      `stt`); the second wake attempt's listening is `more listening`; `PENDING_TTL`;
      `Coordinator::submit_foreground` + `Voice::submit_timed` drop stamps of non-foreground submissions.
- [x] Realtime voice: reused socket 2 s then one fresh try; fresh socket `FRESH_FIRST_AUDIO_TIMEOUT` 5 s.
- [x] `timings` streams (`summarize` takes `AsRef<str>`), a read error is an error.
- [x] Probes: whisper cold/warm first. Verifier is bare `WhisperCli` (not in `speech to text whisper`).
- [x] WARN lines: `model reply rejected (kind)` and the follow-up's no-verdict line carry no text.
