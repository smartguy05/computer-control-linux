# computer-control: Gotchas

> The action loop and input: crates/core/src/action, session/turn.rs, desktop/src/portal/remote_desktop.rs, input/keysym.rs.

- Mutter may ignore keysyms that are not in the current keymap (some Unicode). This is unverified.
- Scroll is discrete at about 100 px per step, so `pixels` is rounded.
- Never let the model type passwords. This is a prompt rule, and window titles are marked untrusted.
