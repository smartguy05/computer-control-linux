# voice-live: Gotchas

> Speech-to-speech APIs: crates/providers/src/realtime/{openai,gemini}, crates/core/src/session/live.rs, crates/assistant/src/voice/live.rs (run_live).

- Claude has no live API, so pipeline mode is used for Claude.
- The transcription model ID inside the OpenAI session.update (gpt-4o-mini-transcribe) may also be stale. OpenAI released GPT-Realtime-Whisper in May 2026.
- gpt-realtime-2 is reportedly scheduled to shut down 2027-06-01 (migrate to GPT-Realtime-2.1).
- Speakers plus an open mic make the model hear itself. Recommend a headset.
