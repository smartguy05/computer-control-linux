# providers: Gotchas

> Chat model clients: crates/providers/src/{anthropic,openai,gemini,demo}, http.rs, catalog.rs; ProviderKind in crates/core/src/config/model.rs.

- Model IDs go stale fast: in Dec 2026 GPT-5 snapshots were removed (Dec 11) and the Gemini Live preview IDs were discontinued. The doc hosts (ai.google.dev, developers.openai.com) were unreachable from the build container, so the IDs came from search snippets.
- reqwest 0.13 has no `rustls-tls` feature. Use `rustls`.
- Both rustls crypto providers end up linked, so `cc_providers::init_tls()` must run before any client is built (see bugs/rustls-dual-crypto-provider).
- A closure parameter in an `async_trait` method must be spelled `&mut (dyn for<'s> FnMut(&'s str) + Send)`.
  With the elided `dyn FnMut(&str)` the default body fails to borrow-check ("`reply` does not live long enough").
- `OpenAi::new(.., None)` is the official API (sends `stream_options`, `max_completion_tokens`); tests point it at a
  mock with `.with_base(uri)`.
