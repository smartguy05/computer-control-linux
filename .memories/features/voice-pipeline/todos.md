# voice-pipeline: Todos

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/app/src/voice.rs.

- [ ] Test on real hardware: mic capture, VAD thresholds, whisper latency with ggml-base.en
- [ ] Barge-in: interrupt TTS when the VAD hears speech during playback (the Speaker::interrupt hook exists)
- [ ] Optional whisper-server (HTTP) mode to avoid model reload per utterance
- [ ] Push-to-talk hotkey (hold) in addition to the toggle
- [ ] Enable cpal `pipewire` feature once libpipewire-0.3-dev is installed, so input_device matches PipeWire node names (C920, Bose…).
- [ ] Verify wake word with real voices; tune default threshold / min_scores (`wake/mod.rs`).
- [ ] Follow-up mode on laptop speakers: echo of the reply is ignored while playing, but a tail may leak; consider a short guard after playback.
