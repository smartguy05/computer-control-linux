# voice-pipeline: Notes

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/app/src/voice.rs.

- Flow: Microphone (16 kHz) → Vad → record_utterance (300 ms pre-roll) → WAV temp file → `whisper-cli -nt -np -l auto` → text.
- TTS: piper `-m voice -f out.wav` with text on stdin. Fallback is `espeak-ng --stdout -v en-us --stdin`. `speakable()` strips markdown and code.
- Models are downloaded by scripts/download-models.sh into ~/.local/share/cclinux/{models,voices}.
