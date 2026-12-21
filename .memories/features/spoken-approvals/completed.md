# spoken-approvals: Completed

> Done items, newest first.

- 2026-12-21: C6a review fixes (14 findings): `interpret_for` + `step_verbs` (a yes must name the step's own
  verb; High ignores neutral "continue/confirm"), closed object lists, trailing "and/then" unfinished,
  everyday yes/no phrasings ("mm hmm", "uh huh", "leave it", "I'll pass"), `is_silence_artefact`; risk:
  more spending/wiping/software/remote wording, looking-vs-committing by clause, typed amount or card form
  then going on = High; guard: issuer prefix+length+Luhn, cards among expiry/CVV, any-whitespace redaction;
  `input::screen` redacts message/say before logging/events and refuses cards split over typing steps;
  live instructions no longer ask the model to speak a question.
- 2026-12-20: C6a, the pure half: Risk/Danger/risk_level/risky_review (High reviewed under `risky`),
  typed card/ID/key refused in the agent loop (`session/input.rs`), `session::approve` (interpret,
  needs_explicit_yes, without_wake) with table and seeded property tests, `session::question` builders,
  `approve_by`/`approve_window_ms`/`approve_retries` (card, 15000, 2), the yes/no `say` rule in
  `control.md` and `live.rs`, docs/ACTIONS.md.
