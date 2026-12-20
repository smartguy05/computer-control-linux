# scheduling: Gotchas

> crates/core/src/schedule, crates/tools/src/schedule, crates/assistant/src/schedule.

- A missed task's card is lost if the app quits before it is answered.
- **Unverified** on the desktop: the reminder card, voice snooze and done, a scheduled background task, missed items after a suspend, and the notify-send fallback.
- "Every morning …, in the background" used to run at once on a background agent, which cannot schedule. `routing::is_for_later` sends such requests to the primary assistant (2026-12-17).
