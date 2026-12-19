# providers: Completed

> Chat model clients: crates/providers/src/{anthropic,openai,gemini,demo}, http.rs, catalog.rs; ProviderKind in crates/core/src/config/model.rs.

- 2026-12-16: Anthropic, OpenAI-compatible, Gemini and demo clients with request/response modules
- 2026-12-16: Shared HTTP client: 90 s timeout, one retry on 429/5xx/connect errors, error redaction
- 2026-12-16: Vision guess from the model name (catalog.rs), including the gpt-6 prefix
- 2026-12-16: wiremock tests for all three HTTP providers
- 2026-12-16: Default IDs updated to gpt-6.3-astra and gemini-flash-latest
- 2026-12-17: Token counts (input, cached, output) logged per call (`http::log_tokens`).
- 2026-12-18: Streamed replies (SSE) on all three providers: `ChatModel::complete_streaming`, `http::post_sse`,
  `sse.rs`, `{anthropic,openai,gemini}/stream.rs`; wiremock tests in `tests/streaming.rs`. See notes.
