# spoken-approvals: Notes

> SPEC §4 (ccwin repo) and §5.4. Pure half in cc-core (phase C6a); the voice confirmer in cc-assistant is part 2.

- Files: `core/src/action/risk/{mod,level,words}.rs` (Risk, Danger, risk_level, risky_review),
  `core/src/session/approve/{mod,words}.rs` (Answer, interpret, needs_explicit_yes, without_wake),
  `core/src/session/question/{mod,describe}.rs` (question builders, read_back, NOT_CAUGHT, WONT_DO),
  `core/src/session/input.rs` (typed-secret block + approval decision, moved out of turn.rs),
  `core/src/memory/guard.rs` (Secret, secret_value, redact). Config: `ControlConfig::{approve_by,
  approve_window_ms, approve_retries}` (card, 15000, 2).
- Agent loop change (only one): under `confirm = "risky"`, `input.rs` calls `risk::risky_review` instead of
  `review_reason`, so a High step nobody flagged ("Install AnyDesk", a pay line only in `say`) is reviewed.
  `every` and `never` are unchanged. A typed card/ID/key is refused under every policy (before the
  allow_actions check), the model gets "blocked: that text looks like a payment card number …", and the
  recorded action's text becomes "[a payment card number]".
- `interpret` order: empty → Unclear; stop phrase anywhere → Stop; any NO word anywhere → Skip; whole
  Explain phrase → Explain; whole Repeat phrase → Repeat; whole utterance affirmative (grammar of YES /
  AGREE / VERB+object / GLUE), no '?', ≤ 12 words → Run (High also needs a YES word and a VERB); else Unclear.
- `needs_explicit_yes(t, High)` = Run at Normal but not at High. Part 2 asks `question::explicit_question`
  once, then interprets the reply at High again.
- Wake word: caller runs `without_wake(transcript, phrase)` first (cc-core can't use cc-assistant's
  `gate::strip_wake`). It keeps punctuation, so "Juniper, yes?" is still a question.
- `background_question` is the old `cc_assistant::confirm::review_question` wording (that fn now delegates).
- Questions never contain secrets: every `say`, message and reason goes through `guard::redact`.

## Judgement calls on ambiguous phrases (recorded for part 2)
- "no problem", "no worries", "no, go ahead" → Skip (a no-word always wins; a wrong no is cheap).
- Uncertain words are a no: "maybe", "perhaps", "probably", "I guess", "I think so", "not sure", "hmm",
  "but", "actually" → Skip. "hmm" is hesitation, not filler.
- Putting off is a no: "later", "yet", "tomorrow", "tonight", "soon" → Skip ("send it tomorrow").
- Filler: um, uh, er, erm, ah, oh, well. "okay" is an answer; "please" is glue (alone → Unclear).
- Unclear: "right" alone, "I know", "know", "yesterday", "yes?", "send it?", "okay?", "hey yes",
  "yes sir, the dog", any sentence with an unknown word, more than 12 words.
- Repeat: "what", "sorry", "pardon", "huh", "come again", "what was that" (whole answer only).
- Explain: "why", "which one", "what will happen", "what do you mean" (whole answer only). "why not" → Skip.
- High: "send it", "do it", "go ahead", "yes do it", "that's right", "yes please" → needs the extra question.
  "yes, send it" also approves a purchase: interpret gets only the level, not the step's verb.
- Normal: "send it" / "buy it" alone (an action word) → Run, as the spec's Run list says.
- "yes, send the email" → Run: an action word may take "it/them/that" or a determiner plus ≤ 2 words.
- High-risk words: "order" (whole word) is a purchase; "orders", "reorder", "PayPal", "display" are not.
  Typed prose before Enter ("how do I install Python") is Normal; only commands (winget/apt/pip install,
  rm -rf, `| sh`, .exe/.msi) and remote-access names are High.
