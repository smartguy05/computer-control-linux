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
- 2026-12-20 (C5): new shared crate `cc-assistant` (crates/assistant). Moved with git mv from crates/app: narrate,
  confirm, privacy, memory/, wiring, voice/, background/ (peek stream → peek/stream.rs), schedule/, overlay/bridge/;
  from cc-ui: messages.rs and the Peek* types. New seams: `Host`/`BackHost`/`BackDeskLife`/`Notifier` (host.rs),
  `Secrets`, `PeekSource`, `OverlaySink` + `OverlayCaps`. greet reads the hour with jiff (no `date`), "show me" goes
  through `AppLauncher`, key and wake word hints use `cc_core::app`. All 87 moved/kept tests still pass (81 in
  cc-assistant's lib). Tests: `crates/assistant/tests/{turn,overlay,peek,hub,portable}.rs`, `crates/app/tests/ui_paths.rs`,
  `overlay::tests::the_extension_version_says_what_the_overlay_can_show`. Added to the `windows` CI job.
- 2026-12-20 (C5b): the daemon's orchestration moved from `crates/app/src/daemon.rs` (472 → 118 lines) into
  `cc_assistant::session` (mod, intercept, events, commands; bodies moved unchanged). The `HotkeySource`/`IpcServer`
  seam is a channel of `cc_assistant::Request` (Toggle, TalkKey, Command), no traits; `Shell` carries the overlay sink,
  caps and notifier. `back::ask` moved to `cc_assistant::background::ask`. Tests: `crates/assistant/tests/{session,
  session_safety,ask_background}.rs`; green on Linux and on the Windows VM.
