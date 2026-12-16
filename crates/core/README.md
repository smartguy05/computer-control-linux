# cc-core

Pure logic and traits. No platform, audio, network or GUI dependencies. Everything else plugs in here.

- `action/`: `Action` (the JSON protocol, see `docs/ACTIONS.md`), `ActionKind`, `parse_action`,
  `parse_chord`, `Pace`.
- `traits/`: `ChatModel`, `RealtimeModel`/`RealtimeSession`, `Desktop`, `Tool`, `SpeechToText`, `TextToSpeech`.
- `session/`: `Agent::run_turn` (observe → plan → confirm → act), `perform`/`execute` for one action,
  `History` (8 exchanges), `Confirmer` + `Decision`, `CancelFlag`, `ToolBox`, `live` (function-tool
  bridge for speech-to-speech APIs).
- `workers/`: `Coordinator` (primary plus up to 2 extra assistants) and `route()` ("meanwhile …").
- `prompt/`: `SystemPrompt`, `StepContext`, `templates/*.md`.
- `config/`: `Config` (TOML, serde defaults), `load`/`save_to`, XDG paths.
- `event.rs`: `AgentEvent`, the stream the UI and TTS consume. `error.rs`: `CoreError`.
- `testing.rs`: `MockModel`, `MockDesktop`, `ScriptedConfirm`, `EchoTool`.

Test: `cargo test -p cc-core`. `tests/agent_loop.rs` drives full turns against the mocks.
