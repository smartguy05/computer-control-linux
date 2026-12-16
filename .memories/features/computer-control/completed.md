# computer-control: Completed

> The action loop and input: crates/core/src/action, session/turn.rs, desktop/src/portal/remote_desktop.rs, input/keysym.rs.

- 2026-12-16: Action schema, parser and chord parsing with tests
- 2026-12-16: Agent loop with confirm, skip, stop, tool feedback and step limit (8 integration tests)
- 2026-12-16: RemoteDesktop input session with restore token
- 2026-12-16: `control.confirm = every|risky|never` (legacy confirm_each_step still works) and `review_seconds`. Action field `"review": true`, plus the backstop heuristics in `core/src/action/risk.rs`. `Confirmer::review` (default = confirm). GTK countdown fallback in `ui/src/panel/step_confirm.rs`.
