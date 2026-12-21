# spoken-approvals: Notes

> SPEC §4 (ccwin repo) and §5.4. Pure half in cc-core (phase C6a); the voice confirmer in cc-assistant is part 2.

- Files: `core/src/action/risk/{mod,level,words,context}.rs` (Risk, Danger, risk_level, risky_review;
  context = clauses, looking verbs, card forms, bare "Run"),
  `core/src/session/approve/{mod,words,step,heard}.rs` (Answer, interpret, interpret_for, step_verbs,
  needs_explicit_yes(_for), without_wake, is_silence_artefact),
  `core/src/session/question/{mod,describe}.rs` (question builders, read_back, NOT_CAUGHT, WONT_DO),
  `core/src/session/input.rs` (typed-secret block + approval decision, moved out of turn.rs),
  `core/src/memory/guard/{mod,card}.rs` (Secret, secret_value, redact; card = issuer + length + Luhn). Config: `ControlConfig::{approve_by,
  approve_window_ms, approve_retries}` (card, 15000, 2).
- Agent loop change (only one): under `confirm = "risky"`, `input.rs` calls `risk::risky_review` instead of
  `review_reason`, so a High step nobody flagged ("Install AnyDesk", a pay line only in `say`) is reviewed.
  `every` and `never` are unchanged. A typed card/ID/key is refused under every policy (before the
  allow_actions check), the model gets "blocked: that text looks like a payment card number …", and the
  recorded action's text becomes "[a payment card number]".
- `interpret` order: empty → Unclear; stop phrase anywhere → Stop; any NO word anywhere → Skip; whole
  Explain phrase → Explain; whole Repeat phrase → Repeat; whole utterance affirmative (grammar of YES /
  AGREE / VERB+object / GLUE / JOIN), no '?', ≤ 12 words, not ending on JOIN ("and", "then") → Run (High
  also needs a YES word and one of the step's own, non-neutral verbs); else Unclear.
- Caller contract (part 2): only pass transcripts of audio with voice activity detected after the question
  finished playing; Whisper invents "Okay."/"Yes." on silence and `interpret` cannot know. Drop
  `is_silence_artefact` transcripts ("[BLANK_AUDIO]", "(music)", "Thank you.", "Thanks for watching!",
  "you") as no answer.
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
- High: only yes-word + the step's own verb (+ "it/them/that", "them all", "pay for it") runs: "yes, buy it",
  "yes buy that", "yes go ahead and pay". "yes, continue", "yes, confirm", "yes, go ahead", "yes, do it",
  "buy it", "yeah" → Unclear + `needs_explicit_yes_for` (the re-ask). Judgement: a neutral word does not show
  the user heard what the step does, so it is not as safe as the verb. `interpret` alone never Runs at High.
- A verb for another action is never a yes: "yes, delete it" / "show it" to a purchase, "delete it" to a
  send → Unclear. `step_verbs`: High = its Danger's synonyms (purchase: buy/purchase/order/pay; money:
  send/transfer/wire/pay; deletion: delete/remove/erase; software: install/run; remote: allow/accept);
  Normal = verbs named in message/say, type/enter for typing, send/submit for the Enter after typing.
- Objects: High only "it/them/that"; Normal also determiner + one known noun ("send the email"). "yes, buy
  the cheaper one", "yes send it to John" → Unclear; "…instead", "yes but only if…" → Skip.
- Everyday: "mm hmm", "uh huh" (joined before filler stripping), "that's fine", "fine", "all right",
  "please do", "go for it", "sure thing", "yes sir/dear" → Run at Normal, never explicit enough at High.
  "nope", "nay", "uh uh", "nuh uh", "cant/wont/isnt", "don t", "leave it", "I'll pass", "decline", "pause"
  → Skip. "uh huh?" → Unclear (question).
- High-risk words: "order" counts only as a verb phrase ("place order", "order now"), not "sort order" or
  "track your order"; "orders", "reorder", "PayPal", "display" are not purchases. Looking verbs (open, view,
  show, go, see, find, track, sort, …) make "payment"/"purchase" Normal in that clause. Commit phrases are
  High: pay now, place order, complete purchase, check out/checkout, subscribe, donate, free trial, book
  now, place bid, renew, reserve, rent, upgrade to. A price on a button is a payment. Going on (Enter,
  next/continue/submit/send/pay/ok) after typing a bare amount → Money; after typing into a card form field
  (message names card/CVV/expiry/security code/billing/sort code/IBAN) → Payment. SmartScreen "Run anyway",
  a bare "Run" button, UAC ("allow this app to make changes", "User Account Control"), downloaded
  program/installer/app, Teams/Zoom "give/allow/request control", "share screen with" → High. Wiping:
  reset this PC, factory reset, format + drive/disk/usb/…, clear browsing data, delete/close account,
  "delete 40 photos" → High.
- Card numbers: issuer prefix + that issuer's length + Luhn (Visa 4: 13/16/19; MC 51-55 and 2221-2720: 16;
  Amex 34/37: 15; Diners, JCB, Discover, UnionPay, Maestro, RuPay ranges). IMEIs and Luhn-valid order numbers
  pass. Split over steps: see gotchas.
  Typed prose before Enter ("how do I install Python") is Normal; only commands (winget/apt/pip install,
  rm -rf, `| sh`, .exe/.msi) and remote-access names are High.
