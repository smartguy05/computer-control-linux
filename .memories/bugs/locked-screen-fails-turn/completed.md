# locked-screen-fails-turn: Completed

> see notes.md

- 2026-12-21: `CoreError::ScreenUnavailable` + `ScreenBlock` (legacy Windows texts too), the step without a
  picture with the user-message note, one refusal then the end, the spoken line, no report offer or retry,
  the live look result and the one prompt rule (`templates/unseen.md`).
  Regression tests: `crates/core/tests/screen_unavailable.rs` (13), `screen_block_tests.rs`,
  `report/trouble_tests/screen.rs`, `prompt::{user,system}` tests, `session::live` tests,
  `assistant/src/narrate/failure.rs` test, `assistant/tests/session_locked.rs`.
