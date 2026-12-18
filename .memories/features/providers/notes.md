# providers: Notes

> Chat model clients: crates/providers/src/{anthropic,openai,gemini,demo}, http.rs, catalog.rs; ProviderKind in crates/core/src/config/model.rs.

- All three send the screenshot as JPEG and ask for JSON output where the API supports it.
- OpenAI official endpoints use `max_completion_tokens`, and custom endpoints use `max_tokens` (Ollama/LM Studio compatibility).
- A custom OpenAI endpoint may run without a key (local servers).
- Gemini sends the key in the `x-goog-api-key` header, never in the URL. Thought parts are skipped when reading replies.
- The demo provider is keyword-driven (chart/pie/diagram/calc/where) and is used for end-to-end tests without keys.
- OpenAI caches the system prompt by itself on Chat Completions (1160 of about 1200 tokens, 2026-12-17). Keep anything that changes out of it.
- 2026-12-17: `image.rs` is the `generate_image` tool for OpenAI and Gemini; see ../image-gen/.
