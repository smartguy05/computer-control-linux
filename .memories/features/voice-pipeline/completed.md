# voice-pipeline: Completed

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/app/src/voice.rs.

- 2026-12-16: Microphone/Speaker on their own threads with a resampler
- 2026-12-16: Energy VAD with tests
- 2026-12-16: WhisperCli STT and Piper/espeak TTS with Fallback
- 2026-12-16: Pipeline wired into the daemon (mic button, `cclinux talk`)
- 2026-12-16: Natural reply voice (`voice.tts = "openai"`, streamed realtime TTS, piper/espeak fallback). `cclinux say` to try voices.
- 2026-12-16: Hands-free wake word (rustpotter, personal recordings): `audio/src/wake/`, `cclinux wakeword setup|test`, loop in `app/src/voice/listen.rs`, follow-up window, barge-in, chimes (`audio/src/tones.rs`).
- 2026-12-16: `voice.input_device` / `output_device` (`audio/src/io/device.rs`); doctor lists devices.
- 2026-12-16: Split `app/src/voice.rs` into `voice/{mod,listen,speak,live,gate}.rs`.
- 2026-12-16: One-breath commands ("Juniper, open my email"). Recording starts at detection with no chime wait or drain, and uses 800 ms pre-roll. `gate::strip_wake` removes the phrase, clipped tails and near-misses (edit distance ≤ 2). If only the name was said, it listens once more. whisper gets `--prompt <phrase>` and `-l en` for `.en` models.
