# silent-step-limit: Todos

> Turns that go wrong: core/src/session/{recovery,turn,cancel,input}.rs, core/src/workers/coordinator.rs, core/src/config/model.rs, assistant/src/narrate/failure.rs, assistant/src/session/{retry,events,intercept,mod}.rs.

- [ ] Real desktop: during a long task, say a correction; the log shows `Heard:` and the next step uses it.
- [ ] Force a step limit (`control.max_steps = 3`), hear the offer, say yes; the log shows the stronger model's tokens.
