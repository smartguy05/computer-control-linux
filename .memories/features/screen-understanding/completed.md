# screen-understanding: Completed

> Screenshots for the model: crates/desktop/src/portal/screenshot.rs, display.rs; crates/capture/src/geometry.rs; AgentEvent::Screen.

- 2026-12-16: Screenshot portal capture
- 2026-12-16: Mutter monitor layout and crop selection with tests
- 2026-12-16: Preview of the latest screenshot in the panel
- 2026-12-17: `look` action: `{"action":"look","monitor":2}` (or `"all"`) shows one monitor for the rest of the turn (`Desktop::screenshot_of`, `monitors`, `shown`; `capture/src/layout.rs::{ordered,pick,describe,fraction_of}` in cc-capture). Monitors are counted left to right; the user message lists them when there are several. Live voice: `look_at_screen {monitor}`. Test: `agent_loop::look_picks_a_monitor_for_the_rest_of_the_turn`.
