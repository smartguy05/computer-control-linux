# ADR 0004: two voice modes, and XDG autostart

**Status**: accepted (2026-12)

**Context.** OpenAI and Gemini offer speech-to-speech WebSocket APIs. Claude doesn't. Local STT and TTS
keep audio on the machine.

**Decision.**
- `pipeline`: energy VAD → whisper.cpp (`whisper-cli`) → any ChatModel → piper (espeak-ng fallback).
- `live`: OpenAI Realtime or Gemini Live, with three function tools (`look_at_screen`,
  `desktop_action`, `use_tool`) bridged to the same confirm and execute path as text turns.
- Start at login with an XDG autostart `.desktop` file (`--hidden`), not a systemd user unit, so
  portals can identify the app ID.

**Consequences.** Claude works through the pipeline. Live mode has lower latency but sends audio to the
provider, and it needs a headset to avoid echo.
