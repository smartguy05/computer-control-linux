# providers: Todos

> Chat model clients: crates/providers/src/{anthropic,openai,gemini,demo}, http.rs, catalog.rs; ProviderKind in crates/core/src/config/model.rs.

- [ ] Verify the default model IDs against the live provider docs on the real machine (claude-sonnet-5-5, gpt-6.3-astra, gemini-flash-latest)
- [ ] Streaming responses (SSE) so `done` messages can start TTS earlier
- [ ] Native tool calling instead of the JSON-in-text action protocol (optional, per provider)
- [ ] Prompt caching for the static system prompt on Anthropic
