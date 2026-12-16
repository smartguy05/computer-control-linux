# cc-audio

Microphone, speaker, VAD and local speech engines. Implements `SpeechToText` and `TextToSpeech`.

- `io/capture.rs`: `Microphone::start(rate)` (cpal, its own thread) → `Vec<i16>` chunks.
- `io/playback.rs`: `Speaker` (`play`, `push` streaming PCM, `interrupt`, `wait`).
- `io/resample.rs`: linear resampling between device and model rates.
- `vad.rs`: energy VAD (900 ms of silence ends an utterance, 200 ms minimum speech, 30 s maximum).
  `record.rs`: `record_utterance` with 300 ms pre-roll.
- `stt/whisper.rs`: `WhisperCli` runs whisper.cpp `whisper-cli` on a temp WAV.
- `tts/piper.rs`, `tts/espeak.rs`: subprocess TTS, chained by `tts::Fallback`. `speakable()` strips markdown.

Test: `cargo test -p cc-audio` (VAD, WAV, resample, text cleaning). Devices and binaries are checked by `cclinux doctor`.
