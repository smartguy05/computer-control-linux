# portability: Completed

> Shared crates on Windows.

- 2026-12-20: `cc_core::app` (AppId, set once, cclinux by default) and `cc_core::home` (no direct `$HOME`);
  store files use unix modes only on unix; `data_dir` is the local data folder; `windows` CI job for
  cc-core, cc-audio, cc-embed. Tests: `app::tests`, `home::tests`, `tests/app_identity.rs` in core, tools,
  audio and providers, store_file concurrency and replace tests.
- 2026-12-20: new shared crate `cc-capture` (crates/capture): geometry, layout, frame, redact and entry moved
  out of cc-desktop unchanged (git mv, unit tests with them). cc-desktop re-exports them at the old paths. Added
  to the `windows` CI job. Tests: `crates/capture/tests/{api,portable}.rs`, `crates/desktop/tests/old_paths.rs`.
- 2026-12-20 (C3): `cc-tools` no longer depends on `cc-desktop`. New cc-core traits `AppLauncher` (+ `AppEntry`),
  `BackDesk` (a `Desktop` too) and `FileIndex`; mocks in `cc_core::testing::platform`. The matcher moved to
  `cc_core::app_match` (also trims `.lnk`); `cc_core::uri` has `percent_decode`. cc-desktop implements the traits
  (`apps::Launcher`, `BackDesktop` in `backdesk/tools.rs`, `files::LocalSearch`). cc-tools added to the `windows`
  CI job. Tests: `crates/tools/tests/{open_app,back_desk,handoff,drafts,files_index,contract,portable}.rs`.
