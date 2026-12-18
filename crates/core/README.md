# cc-core

Pure logic and traits. No platform, audio, network or GUI dependencies. Everything else plugs in here.

- `action/`: `Action` (the JSON protocol, see `docs/ACTIONS.md`), `ActionKind`, `parse_action`,
  `parse_chord`, `Pace`, `shape` (`Shape` for `annotate`, `MonitorPick` for `look`, placing fractions on the desktop).
- `traits/`: `ChatModel`, `RealtimeModel`/`RealtimeSession`, `Desktop`, `Tool`, `SpeechToText`, `TextToSpeech`,
  `Embedder`, `TurnContext` (what is remembered, rendered once per turn).
- `session/`: `Agent::run_turn` (observe → plan → confirm → act), `perform`/`execute` for one action,
  `guide` (point, highlight, annotate, look),
  `History` (8 exchanges), `Confirmer` + `Decision`, `CancelFlag`, `ToolBox`, `live` (function-tool
  bridge for speech-to-speech APIs).
- `workers/`: `Coordinator` (primary queue, background queue, or up to 2 extra assistants without a back desk)
  and `route()` ("in the background …", but "every morning …" goes to the primary, which can schedule).
- `memory/`: `Memory` (entries, usage, search, what goes into prompts), the learning check `cue` and the secrets
  `guard`. See `docs/MEMORY.md`.
- `schedule/`: `Schedule` (saved jobs), `Repeat::next_after`, times in words. Takes the time as an argument.
- `store_file.rs`: `StoreFile`, small data files that are locked, replaced in one step and safe to edit by hand.
- `prompt/`: `SystemPrompt`, `StepContext`, `templates/*.md`.
- `config/`: `Config` (TOML, serde defaults), `load`/`save_to`, XDG paths. `image.rs`: who makes pictures.
- `event.rs`: `AgentEvent`, the stream the UI and TTS consume. `error.rs`: `CoreError`.
- `testing.rs`: `MockModel`, `MockDesktop`, `ScriptedConfirm`, `EchoTool`, `MockEmbedder`.

Test: `cargo test -p cc-core`. `tests/agent_loop.rs` drives full turns against the mocks, and
`tests/background.rs` the background queue.
