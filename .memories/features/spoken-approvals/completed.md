# spoken-approvals: Completed

> Done items, newest first.

- 2026-12-21: C6b, the voice half: `Ask` + `Confirmer::{confirm_step, review_step}` (input.rs passes
  previous step, reason, risk); cc-assistant `approve/` (wanted, Hearing/VoiceHearing/ScriptedHearing,
  window + record: playback end + 300 ms, draining, Onset; converse with Repeat/Explain/explicit re-ask/
  retries; VoiceConfirmer: voice caption, `both` card race with withdraw; reveal by voice; Floor;
  background_reply in the interceptor replacing `background::approval`); `voice/approval.rs`; session
  wiring (`session/approvals.rs`); hands-free loop yields while the floor is open; docs.

- 2026-12-21: C6a second review fixes (15 findings): two-word sounds joined only across one space or
  hyphen, "hm" is hesitation, answers trailing off on filler and transcripts with any symbol or foreign
  question mark are not Run, a determiner object must be a noun the step names, "I didn't catch that" is
  Repeat, more everyday yes/stop/wait answers; streamed `done` answers, parse errors, cut `say`, shape text
  and tool args are redacted; risk: bare Order/payments/purchases High again with context rules, typed
  numbers are money only with money context, "check out" only at the basket, more money/wipe/extension/
  remote wording; cards joined only in printed card shapes.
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
