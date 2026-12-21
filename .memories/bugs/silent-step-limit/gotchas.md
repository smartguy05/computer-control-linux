# silent-step-limit: Gotchas

> Turns that go wrong: core/src/session/{recovery,turn,cancel,input}.rs, core/src/workers/coordinator.rs, core/src/config/model.rs, assistant/src/narrate/failure.rs, assistant/src/session/{retry,events,intercept,mod}.rs.

- Note steps are `done` actions inside a turn; `input::parts_before` skips `done` so they cannot split a card number into safe parts (`tests/secrets.rs`).
- OpenAI and Gemini have no strong model listed: check the provider docs before adding one in `config/model.rs`.
- The ccwin session builds problem reports on this: the retry offer comes first, a report offer only after it fails or is declined.
