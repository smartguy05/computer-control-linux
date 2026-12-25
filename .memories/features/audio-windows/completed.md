# audio-windows: Completed

> Done items for cc-audio on Windows.

- 2026-12-20: Phase C4. Microphone seam (`MicSource`), WASAPI microphone with the OS echo canceller probe,
  `MicHub::os_echo_cancel`, OneCore system voice, `tts::system_voice()`, `exe::program`/`locate`, five state
  tones. Verified in the Windows VM (tests, ignored OneCore tests, `mic_check`, `system_voice`).
- 2026-12-21: Phase C7. The state tones play through `Voice::chime(Tone)`, and the reply chain ends in
  `tts::system_voice_at` (espeak-ng on Linux, OneCore on Windows) at the shared `voice.speech_rate`.
- 2026-12-25: No terminal on Windows: `exe::command` starts every helper with `CREATE_NO_WINDOW`, and a guard test keeps
  other spawns out of the shared crates. Tested on Linux and type-checked for Windows only.
