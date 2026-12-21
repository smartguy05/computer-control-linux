# voice-live: Plans

> Speech-to-speech APIs: crates/providers/src/realtime/{openai,gemini}, crates/core/src/session/live.rs, crates/assistant/src/voice/live.rs (run_live).

- Show live transcripts in the panel as partial bubbles (UiEvent::AssistantPartial exists).
- Add a WebRTC transport for OpenAI if WebSocket latency is too high.
