# computer-control: Gotchas

> The action loop and input: crates/core/src/action, session/turn.rs, desktop/src/portal/remote_desktop.rs, input/keysym.rs.

- Mutter may ignore keysyms that are not in the current keymap (some Unicode). This is unverified.
- Scroll is discrete at about 100 px per step, so `pixels` is rounded.
- Never let the model type passwords. This is a prompt rule, and window titles are marked untrusted.
- 2026-12-18: the unmapped-keysym worry above is now mostly avoided: non-ASCII text is pasted when the overlay
  (v6) is up. Without it (and on the back desk) it is still typed key by key.
