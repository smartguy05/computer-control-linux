# voice-pipeline: Gotchas

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/app/src/voice.rs.

- cpal streams are not Send, so they live on dedicated threads and only channels cross into Tokio.
- whisper.cpp renamed `main` to `whisper-cli`. Older builds have a different binary name (config: whisper_bin).
- Piper from pipx (`piper-tts`) provides the `piper` binary. The voice needs both the .onnx and the .onnx.json next to it.
- Not verified in the container (no audio devices).
