# spoken-approvals: Gotchas

> Traps in cc-core's approval logic.

- `interpret` is a grammar, not a word search: adding a yes-ish word means adding it to YES/AGREE/VERBS/GLUE
  in `approve/words.rs`, and checking `fuzz_tests.rs` still holds (no NO word may ever be Run).
- Every verb `question::step_verb` can return must be in `approve/words.rs` VERBS, or the re-ask
  "Say 'yes, buy it'" can never be satisfied (`the_phrase_it_asks_for_is_accepted_at_high_risk`).
- `review_reason` must stay byte-for-byte (its tests in `risk/mod.rs`); `risky_review` only adds.
- `guard::secret_value` joins digit groups (by whitespace/hyphens) only in printed card shapes (`SHAPES` in
  `guard/card.rs`), so a card typed in odd groups ("41 11 11 …") is missed: a documented limit, traded for
  not refusing phone numbers + ZIP codes. A single unbroken run of more than 19 digits is not searched inside.
- `input::screen` must run before `tracing::info!("step: …")` and `AgentEvent::Planned` (turn.rs and
  `perform`); it redacts `message`/`say`/tool `args` (every string) on every step, `done` replies included.
  `run_input` screens again as a backstop. `Action::validated` redacts `say` and shape text before cutting
  them to length (a cut card is no longer card-shaped), and `parse_action` redacts its errors (serde quotes
  the reply). Streaming: `DoneMessage` holds back the tail that may still be a secret (`guard::settled_len`:
  the last word, the digit groups before it) and hands out only `redact`ed text, so a `ReplyDelta` never
  holds part of a card; the whole message is released when its string closes.
- Split cards: only the run of recent ok `type` steps of pure digits with nothing but Tab between them
  (max 6) is joined. A click or other text resets it. `perform` (live) has no history, so live calls are
  only checked one at a time.
- `interpret` (no step verbs) never returns Run at High: callers must use `interpret_for(…, step_verbs(…))`.
- Risk "looking" rule is per clause (split on punctuation, "and", "then"): only the nouns in
  `money::PAGE_NOUNS` and the word "order" lose their meaning after a looking verb; "Go to checkout" stays
  High. Do not fix a false alarm by deleting a money word: add a context rule (`risk/commit.rs`).
- Danger has no "sell" or "top up" verb: those are Money, so the re-ask says "should I send it?". The step's
  own `say` is the main question; a better verb per phrase is a todo.
- Voice half unverified on a real desktop and microphone: only scripted (`ScriptedHearing`) and pure
  timing tests (`approve/window.rs`, `approve/record.rs`). `VoiceHearing` itself is untested.
- `VoiceHearing::listen` subscribes to the MicHub before the `waiting` tone so the tone's echo queues up
  and is drained; the window opens when the speaker has drained + `GUARD`. Do not subscribe later.
- An answer must start after `QUIET_FRAMES` frames with `rms <= min_rms` inside the window: someone who
  talks into the guard and keeps talking is not heard (fail safe; the brief's rule).
- The stopped cue waits 250 ms (`voice/approval.rs`), because `StopAll` → `voice.stop()` clears the
  speaker queue and would cut it.
- `Voice::ask_aloud` speaks even with `voice.speak_replies = false` (the user chose to answer by voice),
  but returns false with `voice.mode = "off"`: under `voice` every step is then skipped.
- Under `both`, `race` drops the `converse` future when the card wins: everything in `Hearing::listen`
  must be cancel-safe (the floor's `Open` guard, `AtRest` in voice/approval.rs).
- The interceptor now answers a background step through `background_reply` under every `approve_by`
  (card too): a bare "yes" to a High background step is asked again, not run (changed in C6b).
- A dropped question (`both`, the card won) interrupts speech (`Hush` in voice/approval.rs), which also
  cuts a narration it was queued behind; `Talking` in speak.rs clears `is_speaking` on drop, or the
  hands-free loop would think the assistant talks forever.
- Barge-in is out of scope: a wake word + "stop" said while the question plays is ignored (the floor is
  open and playback audio is dropped); it works in the listening window, and the Stop key always works.
