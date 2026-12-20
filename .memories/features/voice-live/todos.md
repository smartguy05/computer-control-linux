# voice-live: Todos

> Speech-to-speech APIs: crates/providers/src/realtime/{openai,gemini}, crates/core/src/session/live.rs, crates/assistant/src/voice/live.rs (run_live).

- [ ] Test against the real APIs (OpenAI gpt-realtime-2, Gemini gemini-3.8-live) on the user's machine
- [ ] Send screenshots as images in Gemini Live (realtimeInput video/image) instead of text-only tool results where supported
- [ ] Echo handling: mute the mic while the speaker plays, or rely on server VAD, and add a setting for it
- [ ] Session resumption for Gemini (session limits) and reconnect on drop
