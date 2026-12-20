# portability: Completed

> Shared crates on Windows.

- 2026-12-20: `cc_core::app` (AppId, set once, cclinux by default) and `cc_core::home` (no direct `$HOME`);
  store files use unix modes only on unix; `data_dir` is the local data folder; `windows` CI job for
  cc-core, cc-audio, cc-embed. Tests: `app::tests`, `home::tests`, `tests/app_identity.rs` in core, tools,
  audio and providers, store_file concurrency and replace tests.
