# Speed: todos

Phase P1 (timing baselines, first safe wins). The failing tests that define it were written first
(TDD red); make them pass:
- [ ] A1 `cc_core::timing::TurnTiming::line` (core/tests/timing_line.rs), `Confirmer::step_timed` and
      the step line's `act` / `paced` / `review` split (core/tests/step_timing.rs),
      `cc_assistant::timing::TurnClock` (assistant/tests/turn_clock.rs), fed by the voice
      (`Voice::clock`, voice/hear.rs, voice/wake_tests.rs) and the fan-out (assistant/tests/session_timing.rs).
      Add `turn timing: ` to `report::log::SAFE_INFO`.
- [ ] A2 `RealtimeTts::warm_timed` (voice connect), `cc_audio::io::start::StartClock` (speaker start).
- [ ] A3 `cc_core::timing::summary` (core/tests/timing_summary.rs), `cclinux timings` (app/src/cli/timings.rs).
- [ ] A4 `cc_assistant::probe` (assistant/tests/probe.rs), `cclinux doctor --timings` (app/src/doctor/timings.rs).
- [ ] A5 his words out of INFO: core `step: {summary}`, voice/turn.rs, the look-alike line in
      listen.rs, follow_up.rs "not for me" (log_privacy.rs, turn.rs, wake_tests.rs).
- [ ] B1 `Voice::wake_command`, `WAKE_CHECK_TIMEOUT` (voice/wake_tests.rs); hands_free calls it.
- [ ] B2 Anthropic system prompt as one cached block (anthropic/request.rs tests).
- [ ] B3 `http::warm`, `ChatModel::warm` (providers/tests/warm.rs), `TextToSpeech::warm` (cc-audio
      Fallback forwards to its first engine), `CONNECT_TIMEOUT`, `FIRST_AUDIO_TIMEOUT`
      (realtime/openai/tts_warm_tests.rs), `Voice::on_warm` (the session warms model + STT hosts).
- [ ] B4 `cc_capture::geometry::prepare_image_async` (capture/tests/prepare_async.rs); call it from
      `desktop/src/wayland.rs` and `backdesk/desktop.rs`.
- [ ] B5 `io/wasapi/duck.rs` `Ducking::decide` + `SetDuckingPreference(TRUE)` in sys.rs (unverified).
