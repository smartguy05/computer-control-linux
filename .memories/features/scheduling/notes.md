# scheduling: Notes

> crates/core/src/schedule, crates/tools/src/schedule, crates/assistant/src/schedule.

- User decisions (2026-12-17): spoken reminders and background tasks only; nothing scheduled acts on the user's own screen.
- Cards reuse `UiEvent::HandOff`, with ids from `CARD_BASE` (2^41), so the extension did not change.
- `narrate::scheduled` speaks the tool's own confirmation, and the tool's usage text tells the model to finish silently.
