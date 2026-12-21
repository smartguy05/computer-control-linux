# silent-step-limit: Completed

> Turns that go wrong: core/src/session/{recovery,turn,cancel,input}.rs, core/src/workers/coordinator.rs, core/src/config/model.rs, assistant/src/narrate/failure.rs, assistant/src/session/{retry,events,intercept,mod}.rs.

- 2026-12-21: regression tests in `core/tests/turn_recovery.rs`, `session::recovery::tests`, `cancel::tests::a_note_needs_a_running_turn`, `config::model::tests`, `narrate::failure::tests`, `narrate::tests::an_empty_answer_is_never_silence`, `session::retry::tests`.
