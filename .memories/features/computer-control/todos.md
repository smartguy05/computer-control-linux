# computer-control: Todos

> The action loop and input: crates/core/src/action, session/turn.rs, desktop/src/portal/remote_desktop.rs, input/keysym.rs.

- [ ] Real-desktop accuracy test (click targets at 100%/200% scaling, on each of two shared monitors, and near the boundary between them)
- [ ] ydotool fallback backend when RemoteDesktop is unavailable
- [ ] Clipboard paste for long or non-keymap text (type is capped at 240 chars)
- [ ] Drag action (press, move, release)
- [ ] Two large monitors side by side shrink to 1568 px wide; small targets may need a higher `screenshot_max_side` or a per-monitor zoom action.
