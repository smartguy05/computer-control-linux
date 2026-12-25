# spoken-approvals: Completed

> Done items, newest first.

- 2026-12-21: C6b review fixes (15 findings): spoken questions take turns (turn lock; two assistants'
  questions never listen at once); live fallback cards never count down (also the live agent); the
  panel takes a DismissCard off its bar; the floor is asking vs open (the wake word cuts a question
  off, "stop" while asking sends StopAll, a cut question is asked again); `listen_on` (tone, guard,
  drain, record, transcribe) tested with a paused clock, `admits` removed; `record.rs` onset latch
  ("o-kay", "uh, yes"); stronger both/floor/window/timing tests; the Stop key ends an open question
  (`Floor::stop`); a partly synthesized line is unheard; the voice-off and unheard notices; background
  unclear yes asked again and "to be sure" once.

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
- 2026-12-22 (B1): questions say the content at stake (`action::about`): the gist, a command in full up to 240
  characters, "a password" for a password, and "To hear all of it, say: what is it" when there is more.
  New Explain phrases: "what is it", "what's it", "what is that", "what's that", "read it (out / to me)",
  "what does it say", "what did you type"; the explanation reads `About::full`.
- 2026-12-23: steps that only look run without asking under `confirm = "risky"`, in the foreground and in a background
  task (`risk/harmless.rs`, `command/readonly/`); the prompts, the live schema and ACTIONS.md flag only consequences.
  Tests: `readonly_tests.rs`, `harmless_tests/`, `prompt/review_tests.rs`, `core/tests/harmless_steps.rs`.
- 2026-12-23: a click or key that only looks for, downloads or checks on an installer runs without asking
  (`risk/fetching.rs`, tests in `fetching_tests.rs` and `core/tests/approvals.rs`).
- 2026-12-23: a download he did not ask for is asked, one he asked for is not (`risk/download.rs`,
  `workers/asked/download.rs`, `session/consent.rs`; tests: `download_tests.rs` in risk, asked and question,
  `core/tests/download_{consent,links,tasks}.rs`, `assistant/tests/approve_download.rs`).
