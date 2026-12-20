# privacy: Gotchas

> Hidden ("sensitive") apps: crates/core/src/privacy, session/hide.rs; desktop/src/shell/shield.rs, wayland.rs; capture/src/redact.rs (cc-capture); assistant/src/privacy.rs, confirm.rs; extension privacy.js. User docs: docs/PRIVACY.md.

- **Unverified on a real desktop** (the installed extension is still v4 until log out/in): the whole
  path from `Windows` to a blurred JPEG, fractional scaling (frame rects are assumed to be logical
  pixels like the monitor rects), menus and popups of hidden apps, two monitors with `look`, the card
  and the pill menu with a real pointer. Checklist: docs/TROUBLESHOOTING.md "Hidden apps".
- Never let the model show a hidden app. No action, tool or spoken phrase routed through the model;
  only `Confirmer::reveal` and `UiCommand::Privacy` (from the extension's signal) change allowances.
- An invisible window must never count as a cover, or what is under it is sent sharp. `listWindows`
  therefore requires `actor.visible`, `showing_on_its_workspace()` and the active workspace.
- A translucent window (terminal with transparency) on top of a hidden app shows it through.
- Workspace-switch and open/close animations draw clones, not where the list says: a brief leak.
- Apps without a desktop file get their GTK application ID or WM class as `app`.
- The back desk has no extension; `open_app` refuses sensitive apps there (`tools/src/apps.rs`).
  `open` with a file could still start one through its default handler: not covered.
- `MockDesktop::with_hidden`: the hidden app is the left half of the screen and has the keyboard.
- Headless harness: pass the test apps' names through to the inner script, and wait for
  `global.get_window_actors()` to fill (apps take several seconds on a bare session).
