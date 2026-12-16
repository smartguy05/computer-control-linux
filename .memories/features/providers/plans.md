# providers: Plans

> Chat model clients: crates/providers/src/{anthropic,openai,gemini,demo}, http.rs, catalog.rs; ProviderKind in crates/core/src/config/model.rs.

- Add a `cclinux models` command that lists the provider's available models (GET /models) to catch stale IDs.
- Per-provider capability probe at startup (vision and JSON mode) cached in data_dir.
