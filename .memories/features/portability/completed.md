# portability: Completed

> Shared crates on Windows.

- 2026-12-20: `cc_core::app` (AppId, set once, cclinux by default) and `cc_core::home` (no direct `$HOME`);
  store files use unix modes only on unix; `data_dir` is the local data folder; `windows` CI job for
  cc-core, cc-audio, cc-embed. Tests: `app::tests`, `home::tests`, `tests/app_identity.rs` in core, tools,
  audio and providers, store_file concurrency and replace tests.
- 2026-12-20: new shared crate `cc-capture` (crates/capture): geometry, layout, frame, redact and entry moved
  out of cc-desktop unchanged (git mv, unit tests with them). cc-desktop re-exports them at the old paths. Added
  to the `windows` CI job. Tests: `crates/capture/tests/{api,portable}.rs`, `crates/desktop/tests/old_paths.rs`.
