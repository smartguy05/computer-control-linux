# voice-pipeline: Todos

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/assistant/src/voice/.

- [ ] Test on real hardware: mic capture, VAD thresholds, whisper latency with ggml-base.en
- [ ] Barge-in: interrupt TTS when the VAD hears speech during playback (the Speaker::interrupt hook exists)
- [ ] Optional whisper-server (HTTP) mode to avoid model reload per utterance
- [ ] Enable cpal `pipewire` feature once libpipewire-0.3-dev is installed, so input_device matches PipeWire node names (C920, Bose…).
- [ ] Verify wake word with real voices; tune default threshold / min_scores (`wake/mod.rs`).
- [ ] Follow-up mode on laptop speakers: echo of the reply is ignored while playing, but a tail may leak; consider a short guard after playback.
- [ ] Read the `step N timing` / `voice timing` lines from real use and decide on whisper-server, screenshot
      during transcription, and an early "Heard: …" caption (plan 2d; never shorten silence_ms: the user speaks slowly).
- [ ] Push-to-talk **hold** (listen while the key is held, send on release). Tap-to-talk is done; the user chose
      tap on 2026-12-18, so this is low priority. GlobalShortcuts has Activated/Deactivated for it.
- [ ] Verify by voice: the Super+Alt+Space tock, tap to talk with the wake loop paused, a second press cancels,
      and the follow-up window still opens after the reply.
- [ ] Verify streamed replies by voice (2026-12-18): first-audio time with RealtimeTts vs piper, gaps between
      batches, Stop mid-stream, and the follow-up window after a streamed reply. Compare with `stream_replies = false`.
- [ ] P2 follow-ups: try the carry-on and graded wait by voice with the owner (log lines `hands-free: he went on`,
      `turn check: 0.xx`, timings `extra wait` / `carried on`); tune `turn_send_at` from real scores; a
      test for the session fan-out calling `Voice::on_turn_event` (wired in `session/events.rs`, no test).
