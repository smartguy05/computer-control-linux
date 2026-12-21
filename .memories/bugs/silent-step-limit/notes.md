# silent-step-limit: Notes

> Turns that go wrong: core/src/session/{recovery,turn,cancel,input}.rs, core/src/workers/coordinator.rs, core/src/config/model.rs, assistant/src/narrate/failure.rs, assistant/src/session/{retry,events,intercept,mod}.rs.

- Symptom (2026-12-21): a Discord search clicked the same spot 3 times, used all 20 steps and stopped without a word; the user's spoken correction queued, ran without context and got `done ""`.
- Root cause: foreground `StepLimit` was only a pill caption; failed turns were not in history; speech during a turn was queued as a new request.
- Fix: speech while the primary runs goes into the turn (`CancelFlag::note_if_running`, one lock with the running flag; a stop word cancels); `drive` records notes, a repeat nudge at the 3rd same step (`recovery::repeated`) and a last-step wrap-up; failed turns go into history (`recovery::failure_summary`); `narrate::failure::line` speaks failures with `voice.finish`; an empty answer to a turn that did nothing asks to rephrase.
- Retry offer: `model.escalate_model` (empty: `ProviderKind::default_strong_model`, else same model; always effort High; `off` disables). The coordinator swaps `agent.model` for one turn (`submit_strong`), keeping history; no AgentFactory change. `session::retry::Offer` holds it for `follow_up_ms`; the interceptor answers it after the spoken-approval floor check. A retry's own failure is not offered again.
