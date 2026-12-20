# spoken-approvals: Gotchas

> Traps in cc-core's approval logic.

- `interpret` is a grammar, not a word search: adding a yes-ish word means adding it to YES/AGREE/VERBS/GLUE
  in `approve/words.rs`, and checking `fuzz_tests.rs` still holds (no NO word may ever be Run).
- Every verb `question::step_verb` can return must be in `approve/words.rs` VERBS, or the re-ask
  "Say 'yes, buy it'" can never be satisfied (`the_phrase_it_asks_for_is_accepted_at_high_risk`).
- `review_reason` must stay byte-for-byte (its tests in `risk/mod.rs`); `risky_review` only adds.
- `guard::secret_value` sees a run of digits/spaces/hyphens as one number, so two phone numbers in a row can
  (rarely) pass Luhn as 13-19 digits and be refused when typed. Fail-safe, but it would surprise a user.
- The card number still appears in the `Planned` AgentEvent (UI) before the step is refused; only the
  step history sent back to the model is redacted.
- Unverified on a real desktop: nothing here touches audio yet.
