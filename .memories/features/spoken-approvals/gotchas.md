# spoken-approvals: Gotchas

> Traps in cc-core's approval logic.

- `interpret` is a grammar, not a word search: adding a yes-ish word means adding it to YES/AGREE/VERBS/GLUE
  in `approve/words.rs`, and checking `fuzz_tests.rs` still holds (no NO word may ever be Run).
- Every verb `question::step_verb` can return must be in `approve/words.rs` VERBS, or the re-ask
  "Say 'yes, buy it'" can never be satisfied (`the_phrase_it_asks_for_is_accepted_at_high_risk`).
- `review_reason` must stay byte-for-byte (its tests in `risk/mod.rs`); `risky_review` only adds.
- `guard::secret_value` looks at every window of digit groups joined by whitespace/hyphens, so a phone number
  followed by other digits could in theory form a card (issuer prefix + length + Luhn all needed: rare).
  A single unbroken run of more than 19 digits is not searched inside (documented limit in `guard/card.rs`).
- `input::screen` must run before `tracing::info!("step: …")` and `AgentEvent::Planned` (turn.rs and
  `perform`); it redacts `message`/`say` on every step, `done` replies included. `run_input` screens again as
  a backstop. Tool `args` are not redacted.
- Split cards: only the run of recent ok `type` steps of pure digits with nothing but Tab between them
  (max 6) is joined. A click or other text resets it. `perform` (live) has no history, so live calls are
  only checked one at a time.
- `interpret` (no step verbs) never returns Run at High: callers must use `interpret_for(…, step_verbs(…))`.
- Risk "looking" rule is per clause (split on punctuation, "and", "then"): only the bare nouns "payment" and
  "purchase" lose their meaning after a looking verb; "Go to checkout" stays High.
- Unverified on a real desktop: nothing here touches audio yet.
