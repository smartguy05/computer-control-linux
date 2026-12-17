# voice-pipeline: Notes

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/app/src/voice.rs.

- Flow: Microphone (16 kHz) → Vad → record_utterance (300 ms pre-roll) → WAV temp file → `whisper-cli -nt -np -l auto` → text.
- TTS: piper `-m voice -f out.wav` with text on stdin. Fallback is `espeak-ng --stdout -v en-us --stdin`. `speakable()` strips markdown and code.
- Models are downloaded by scripts/download-models.sh into ~/.local/share/cclinux/{models,voices}.

## Narration of unseen work (2026-12-16)
- `app/src/narrate.rs` (`Narrator`, pure, tested) picks a spoken line for work the user can't see:
  web_search ("Searching the web for <query>"), find_files, draft_email, chart, diagram, unknown tools,
  and the start of a background task. Clicks/typing/open/open_app/calculator/hand_off stay quiet.
  Once per tool per turn; background workers only announce their start (hand-off speaks the end).
- `Voice::narrate` shares a `tokio::sync::Mutex` queue with `speak`, so a narration finishes before the
  reply starts; it never opens the follow-up window. `voice.narrate = true` turns it off/on.
- Asked for after a research task ran a silent web search and the only feedback was the pill text.
