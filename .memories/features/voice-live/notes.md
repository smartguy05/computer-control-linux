# voice-live: Notes

> Speech-to-speech APIs: crates/providers/src/realtime/{openai,gemini}, crates/core/src/session/live.rs, crates/assistant/src/voice/live.rs (run_live).

- Three function tools: look_at_screen, desktop_action (one Action), use_tool (name + args). All of them go through the same confirm and execute path as text turns.
- OpenAI: wss://api.openai.com/v1/realtime?model=…, GA event names (beta names also accepted), PCM16 at 24 kHz, voice marin, input transcription via gpt-4o-mini-transcribe.
- Gemini: BidiGenerateContent WebSocket, key in the x-goog-api-key header, 16 kHz in and 24 kHz out, voice Kore.
- 2026-12-17: `look_at_screen` takes an optional `monitor` (from 1, leftmost; 0 or absent = all) and answers with the monitor list (`live::look_reply`). `desktop_action` also takes `annotate` with `shapes`. `LiveCall::Act` holds a `Box<Action>` (clippy: large enum variant).
