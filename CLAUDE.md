# CLAUDE.md: guide for AI coding agents

`AGENTS.md` is a symlink to this file. Read this first, then the `.memories/` folder for the area you
are touching.

## What this is
`cclinux` is a Rust voice and vision desktop assistant for Ubuntu 26.04, GNOME and Wayland. It takes a
screenshot, asks a model for **one JSON action**, has the user confirm it, injects input through XDG
portals, and repeats. Voice runs either as a local pipeline (whisper.cpp → model → piper) or through
live speech-to-speech APIs (OpenAI Realtime, Gemini Live).

## Crate map (dependencies point inward to `cc-core`)
```
crates/core       cc-core       pure logic + traits. No platform or network I/O.
  action/           Action schema, parse (JSON extraction), keys (chords), pace
  traits/           ChatModel, Desktop, Tool, SpeechToText, TextToSpeech, RealtimeModel
  session/          Agent::run_turn (observe→plan→confirm→act), history, confirm, cancel, live bridge
  workers/          Coordinator (≤3 parallel assistants), routing ("meanwhile …")
  prompt/           system/user prompt rendering, templates/*.md
  config/           Config (serde, TOML), XDG paths
  testing.rs        MockModel, MockDesktop, ScriptedConfirm, EchoTool, used by every test
crates/providers  cc-providers  anthropic/ openai/ gemini/ demo/ (HTTP) + realtime/{openai,gemini} (WebSocket)
crates/desktop    cc-desktop    Wayland: portal/{screenshot,remote_desktop,global_shortcuts,tokens}, display (Mutter), input/keysym, apps/
crates/audio      cc-audio      io/{capture,playback,resample} (cpal), vad, record, stt/whisper, tts/{piper,espeak}
crates/tools      cc-tools      calculator, chart/, diagram/, apps (open/launch), drafts/ (.eml), svg → png (resvg)
crates/ui         cc-ui         GTK4 panel/ (window, transcript, input, step_confirm, preview), tray (ksni), messages
crates/app        cclinux       the binary: cli, daemon, wiring, voice, ipc, confirm, secrets, doctor
```
Rule: platform crates implement `cc-core` traits and never depend on each other. Only `app` wires them
together. `ui` talks to the rest through `UiEvent`/`UiCommand` over async-channel.

## Commands
```bash
scripts/dev-check.sh                 # fmt --check, clippy -D warnings, tests (what CI runs)
cargo test -p cc-core                # fast: the agent loop against mocks
cargo run -p cclinux -- --demo ask "draw a bar chart"   # end-to-end without a key or desktop
cargo run -p cclinux -- doctor
```
Build deps (Ubuntu): `libgtk-4-dev libasound2-dev libdbus-1-dev pkg-config`.

## Conventions
- **TDD**: write or extend a test first. Core logic is tested against `cc_core::testing` mocks, HTTP
  providers with `wiremock`, renderers with structural asserts. Never hit real APIs in tests.
- Errors: `cc_core::CoreError` (thiserror) in libraries, `anyhow` only in `crates/app`.
- One responsibility per file. Keep files under about 400 lines and split into a module folder before
  they grow past that.
- `unsafe` is forbidden (workspace lint). Clippy warnings are errors in CI.
- **Secrets**: API keys come only from env vars (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`,
  `GEMINI_API_KEY`) or the keyring (`cclinux key set`). Never put them in config, logs, errors or tests.
  `http.rs` redacts `key=`.
- **Safety defaults stay off**: `screen_context=false`, `allow_actions=false`, `confirm_each_step=true`.
  The model never types passwords (prompt rule), and window titles are passed as untrusted data.
- No model identifiers in commit messages. Model IDs live only in `config/model.rs`
  (`ProviderKind::default_model`) and `providers/src/realtime/*/mod.rs` (`DEFAULT_MODEL`).
  They go stale fast, so check them against the provider docs.
- The action protocol is a public contract. If you change it, update `prompt/templates/*.md`,
  `docs/ACTIONS.md` and the parser tests together.

## Things that cannot be tested in CI or containers
Portals, GNOME dialogs, audio devices, whisper/piper binaries and live APIs. Use
`docs/TROUBLESHOOTING.md` (manual checklist) on a real Ubuntu desktop and record results in
`.memories`.

## Memories (`.memories/`)
Working knowledge that outlives a session. **Update it as you work, not just at the end.**
- `.memories/features/<feature>/` and `.memories/bugs/<bug-slug>/`, each holding
  `todos.md`, `notes.md`, `gotchas.md`, `completed.md` and `plans.md`.
- Before touching an area, read its folder. When you finish a todo, move it to `completed.md` with the
  date. Record surprises in `gotchas.md`.
- For a new bug, create `bugs/<short-slug>/` with all five files (`.memories/README.md` has the
  template). Note the root cause and the regression test.
