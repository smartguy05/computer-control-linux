# scheduling: Notes

> crates/core/src/schedule, crates/tools/src/schedule, crates/assistant/src/schedule.

- User decisions (2026-12-17): spoken reminders and background tasks only; nothing scheduled acts on the user's own screen.
- Cards reuse `UiEvent::HandOff`, with ids from `CARD_BASE` (2^41), so the extension did not change.
- `narrate::confirmation` speaks the tool's own short line (`Confirm::Say`), never its message, and the tool's usage text tells the model to finish silently.
- A task's short name (`schedule/title.rs`): the model's title counts only when its whole words are in one sentence of
  the text, outside its "do not", with that sentence's "only"/"except", and it leaves out no act he must hear of
  (delete, send, buy, pay, install … `ACTS`; not one under a "do not"). Otherwise the text's first words, or the act
  they leave out with "and more". The verb lists are heuristics; the whole text is on a card when the task is set.
- A reminder's words are said whole, or as a first clause "and more", or not at all when a cut could mean something
  else ("Do not take the blue pills with …"): `spoken::fact`, also for memories.
- A reminder that comes due is read whole: it is what he asked to hear, not a confirmation.
