# voice-pipeline: Completed

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/app/src/voice.rs.

- 2026-12-16: Microphone/Speaker on their own threads with a resampler
- 2026-12-16: Energy VAD with tests
- 2026-12-16: WhisperCli STT and Piper/espeak TTS with Fallback
- 2026-12-16: Pipeline wired into the daemon (mic button, `cclinux talk`)
