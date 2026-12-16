# voice-pipeline: Todos

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/app/src/voice.rs.

- [ ] Test on real hardware: mic capture, VAD thresholds, whisper latency with ggml-base.en
- [ ] Barge-in: interrupt TTS when the VAD hears speech during playback (the Speaker::interrupt hook exists)
- [ ] Optional whisper-server (HTTP) mode to avoid model reload per utterance
- [ ] Push-to-talk hotkey (hold) in addition to the toggle
