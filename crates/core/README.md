# cc-core

Pure logic and traits. No platform, audio, network or GUI dependencies. Everything else plugs in here.

- `action/`: `Action` (the JSON protocol, see `docs/ACTIONS.md`), `ActionKind`, `parse_action`,
  `parse_chord`, `Pace`, `shape` (`Shape` for `annotate`, `MonitorPick` for `look`, placing fractions on the desktop),
  `risk/` (`review_reason`; `Risk`, `Danger`, `risk_level`, `risky_review`: what is High risk).
- `traits/`: `ChatModel`, `RealtimeModel`/`RealtimeSession`, `Desktop`, `Tool`, `SpeechToText`, `TextToSpeech`,
  `Embedder`, `TurnContext` (what is remembered, rendered once per turn), and what tools need from a platform:
  `AppLauncher` + `AppEntry` (`launcher.rs`), `BackDesk` (`backdesk.rs`, a `Desktop` too) and `FileIndex` (`files.rs`).
- `app_match.rs`: `find_best`, the shared rules for matching a user's words to an `AppEntry` (name, generic name,
  id without `.desktop`/`.lnk`, prefix, part, keyword). `uri.rs`: `percent_decode`, `file_uri_lines`.
- `screen_block.rs`: `ScreenBlock` (Locked, PermissionPrompt, Other) for `CoreError::ScreenUnavailable`:
  `note` (the user-message line), `spoken` (what the user is told), `of_error` / `in_message` (also the
  legacy Windows `Desktop` texts starting `locked:` / `secure desktop:`).
- `session/`: `Agent::run_turn` (observe → plan → confirm → act; `observe`: the screenshot, and a step
  without one while the screen cannot be seen: needs-screen steps and tools refused, `Desktop::screen_block`
  asked before planning one), `perform`/`execute` for one action,
  `guide` (point, highlight, annotate, look), `hide` (asking the user to show a hidden app, what the model is told),
  `History` (8 exchanges), `Confirmer` + `Decision`, `CancelFlag`, `ToolBox`, `live` (function-tool
  bridge for speech-to-speech APIs), `input` (refusing typed secrets, the approval decision, `execute`),
  `approve` (`Answer`, `interpret`, `interpret_for` + `step_verbs`, `needs_explicit_yes`, `without_wake`,
  `is_silence_artefact`: spoken answers) and `question`
  (what is asked aloud: confirm, review, reveal, background, the High-risk re-ask, `read_back`).
- `workers/`: `Coordinator` (primary queue, background queue, or up to 2 extra assistants without a back desk)
  and `route()` ("in the background …", but "every morning …" goes to the primary, which can schedule).
- `memory/`: `Memory` (entries, usage, search, what goes into prompts), the learning check `cue` and the secrets
  `guard` (`is_secret` for memory; `secret_value` and `redact` for typed and spoken text). See `docs/MEMORY.md`.
- `privacy/`: hidden ("sensitive") apps. `Policy` (what is marked, what is allowed for a request or a
  time), `regions` (the shell's window list → the areas to blur and keep input out of), `named_in`.
  See `docs/PRIVACY.md`.
- `report/`: problem reports, the pure half (`docs/REPORTS.md`): `trouble` (`Detector`: when to offer,
  with a fake clock in tests; `reason.rs`: `Trouble`, `Reason`), `phrases` (direct requests, complaints,
  whole complaints, repeats), `build` + `scrub` (the redacted report: secrets, hidden apps, size), `duplicate`, `deliver`,
  `outbox` (private queue, the day's count, the
  detector's `Remembered` cool-down and offers), `marker` (did the last run crash). `traits/issues.rs`:
  `IssueTracker`, `SendFailure` (in `CoreError::Tracker`); `testing::MockTracker`. `config/report.rs`: `[report]`.
- `schedule/`: `Schedule` (saved jobs), `Repeat::next_after`, times in words. Takes the time as an argument.
- `store_file.rs`: `StoreFile`, small data files that are locked, replaced in one step and safe to edit by hand.
  Modes 0600/0700 on unix only; the lock is std's `File::lock`, so it works on Windows too.
- `app.rs`: `AppId` and `app::set`/`current`/`name`. The binary sets it once at startup; until then it is
  `cclinux`. Folders (`ProjectDirs`), `Pictures/<app>`, temp files, thread names, the user agent and hints
  ("run `cclinux key set …`") come from it.
- `home.rs`: `home_dir` (the `directories` crate: `$HOME` on Linux, the profile folder on Windows),
  `expand_home`/`expand_home_in` (`~/`, plus `~\` on Windows) and `collapse_home`.
- `prompt/`: `SystemPrompt`, `StepContext`, `templates/*.md` (`desktop.md` holds the scam and password
  rules every desktop prompt has; `listener.md` is added with `SystemPrompt::listener`, from
  `voice.describe_for_listening`).
- `config/`: `Config` (TOML, serde defaults), `load`/`save_to`, XDG paths (`data_dir` is the local data
  folder: the same on Linux, `%LOCALAPPDATA%\<app>\data` on Windows), `default_data_file` (default model
  paths, `~/.local/share/<app>/…` on unix), `config_path_from` (`<PREFIX>_CONFIG` names another file).
  `profile.rs`: `profile = "eyes_free"` (`parse` lays the file over the profile's table, so the file's
  own values win; `describe` is what `<app> config --show` prints). `voice.rs`: `TurnCheck`
  (`true | false | "if_key"`). `ui.rs`: `[ui]` with `stop_hotkey`, `big_key`, `scale`, `high_contrast`.
  `image.rs`: who makes pictures. `privacy.rs`: `[privacy]`.
- `traits/rate.rs`: `SpeechRate`, the shared, clamped speaking rate every voice engine reads.
- `event.rs`: `AgentEvent`, the stream the UI and TTS consume. `error.rs`: `CoreError`.
- `testing/`: `MockModel`, `MockDesktop` (`with_hidden` for a hidden app), `ScriptedConfirm`, `RevealConfirm`,
  `EchoTool`, `MockEmbedder`; `platform.rs`: `MockLauncher`, `MockBackDesk`, `MockFileIndex`, `app_entry`.

Builds on Windows too: `cargo clippy -p cc-core --all-targets --target x86_64-pc-windows-msvc`.

Test: `cargo test -p cc-core`. `tests/agent_loop.rs` drives full turns against the mocks, and
`tests/background.rs` the background queue, `tests/approvals.rs` the High-risk review and typed-secret block.
