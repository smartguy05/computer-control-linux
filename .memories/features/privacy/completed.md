# privacy: Completed

> Hidden ("sensitive") apps: crates/core/src/privacy, session/hide.rs; desktop/src/shell/shield.rs, wayland.rs; capture/src/redact.rs (cc-capture); assistant/src/privacy.rs, confirm.rs; extension privacy.js. User docs: docs/PRIVACY.md.

- 2026-12-18: First version, as in notes.md. Tests: `core/src/privacy/tests.rs` (policy, occlusion,
  name match), `capture/src/redact.rs` (pixels; cc-capture), `core/tests/agent_loop.rs` (refusal, allow
  once, request end, live step), `assistant/src/privacy.rs`, `assistant/src/confirm.rs`, bridge mapping.
  Headless GNOME 50.1: `Version` 5, `Windows` with two apps (top-most first, focus flag),
  `SetPrivacy` → menu rows and the eye icon, bad JSON only warns, `PrivacyChanged` is emitted.
