# cc-providers

Implements `ChatModel` and `RealtimeModel` from cc-core.

- `chat_model(&ModelConfig, key)` returns Anthropic, OpenAI-compatible, Gemini or Demo.
- `realtime_model(&VoiceConfig, key)` returns OpenAI Realtime or Gemini Live (WebSocket, `realtime/socket.rs`).
- `init_tls()` must be called once at startup because both rustls crypto backends are linked.
- `http.rs`: shared reqwest client, one retry, error shortening, key redaction, and `log_tokens` (input, cached
  and output tokens of each call).
- `image.rs`: the `generate_image` tool (OpenAI or Gemini). `openai/search.rs`: the `web_search` tool. `realtime/openai/tts.rs`: the natural reply voice.
- `catalog.rs`: vision support guessed from the model name.
- `github/`: `GitHub`, cc-core's `IssueTracker` for problem reports over the REST API (issues, labels,
  comments, and screenshots committed to a separate files repository with the Contents API). Nothing is sent
  to a repository GitHub does not say is private. The token goes only in `Authorization` and is taken
  out of every error; statuses become `SendFailure`s (`request.rs`, a secondary rate limit is `Busy`).
  `tests/github.rs` and `tests/github_setup.rs` use wiremock only.
- Each provider folder has `request.rs` (build JSON), `response.rs` (parse) and `mod.rs` (the trait impl).

Test: `cargo test -p cc-providers`. `tests/http_providers.rs` uses wiremock, and the realtime event
encoding and decoding have unit tests. No test talks to a real API.
