# locked-screen-fails-turn: Gotchas

> see notes.md

- The session sees only `AgentEvent::Error`'s text: keep `ScreenBlock::in_message` in step with the
  variant's Display ("screen unavailable: <plain>") and `CoreError::Desktop`'s ("desktop: ").
- `ScreenBlock::plain` must have no ':' (tests): it goes into the note and the Display.
- The permission-prompt spoken line names Windows (SPEC §6.3) although it is shared code; Linux never
  reports that reason.
- MockDesktop's blocked input is not logged in `calls()`, so "nothing sent" is checked by an empty log.
- Live voice builds a fresh `Turn` per `desktop_action`, so "one refusal then the end" never applies
  there: each call just answers the refusal text (there is no turn to end); the probe keeps it from asking.
- `turn.rs` is at ~400 lines: new blocked-screen logic goes in `observe.rs`.
