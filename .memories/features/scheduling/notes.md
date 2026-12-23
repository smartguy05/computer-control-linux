# scheduling: Notes

> crates/core/src/schedule, crates/tools/src/schedule, crates/assistant/src/schedule.

- User decisions (2026-12-17): spoken reminders and background tasks only; nothing scheduled acts on the user's own screen.
- Cards reuse `UiEvent::HandOff`, with ids from `CARD_BASE` (2^41), so the extension did not change.
- `narrate::confirmation` speaks the tool's own short line (`Confirm::Say`), never its message, and the tool's usage text tells the model to finish silently.
- A model-written title counts only when each of its meaningful words is in the task's text (first five letters), so a
  task cannot be announced as something else; otherwise the text's first words name it.
- A reminder that comes due is read whole: it is what he asked to hear, not a confirmation.
