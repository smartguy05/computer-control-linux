# computer-control: Completed

> The action loop and input: crates/core/src/action, session/turn.rs, desktop/src/portal/remote_desktop.rs, input/keysym.rs.

- 2026-12-16: Action schema, parser and chord parsing with tests
- 2026-12-16: Agent loop with confirm, skip, stop, tool feedback and step limit (8 integration tests)
- 2026-12-16: RemoteDesktop input session with restore token
- 2026-12-16: `control.confirm = every|risky|never` (legacy confirm_each_step still works) and `review_seconds`. Action field `"review": true`, plus the backstop heuristics in `core/src/action/risk.rs`. `Confirmer::review` (default = confirm). GTK countdown fallback in `ui/src/panel/step_confirm.rs`.

- 2026-12-18: Clipboard paste. `type` takes up to 4000 chars with `\n`/tabs; `capture/src/entry.rs` (cc-capture)
  decides: plain ASCII ≤ 60 chars typed, else pasted through the overlay (v6 `PasteBegin`/`PasteEnd`,
  `shell/clipboard.rs`), Ctrl+Shift+V in terminals (focused app id from `Windows`), old clipboard restored
  after 400 ms (extension also self-restores after 5 s). No overlay / back desk: typed line by line with
  Shift+Enter. The model never reads the clipboard. **Unverified on the real desktop.**
