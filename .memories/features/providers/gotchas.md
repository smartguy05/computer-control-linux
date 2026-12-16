# providers: Gotchas

> Chat model clients: crates/providers/src/{anthropic,openai,gemini,demo}, http.rs, catalog.rs; ProviderKind in crates/core/src/config/model.rs.

- Model IDs go stale fast: in Dec 2026 GPT-5 snapshots were removed (Dec 11) and the Gemini Live preview IDs were discontinued. The doc hosts (ai.google.dev, developers.openai.com) were unreachable from the build container, so the IDs came from search snippets.
- reqwest 0.13 has no `rustls-tls` feature. Use `rustls`.
- Both rustls crypto providers end up linked, so `cc_providers::init_tls()` must run before any client is built (see bugs/rustls-dual-crypto-provider).
