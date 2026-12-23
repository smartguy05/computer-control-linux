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
- Voice half unverified on a real desktop and microphone: only scripted (`ScriptedHearing`) and timing
  tests over channels with a paused clock (`approve/{window,record,listen}.rs`). `VoiceHearing` and
  `Voice::approval_answer` are thin wrappers over `listen_on`; they are not tested themselves.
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
- The floor has two levels (C6b review fixes): **asking** (from waiting for the speech queue to the
  answer; the interceptor holds back submits, a "stop" sends StopAll) and **open** (listening only; the
  hands-free loop yields). Do not make the hands-free loop yield while only asking: the wake word must
  still cut the question (and any narration before it) off. A cut-off question (`Played::Cut`) is asked
  again (a repeat), so the "stop" the hands-free loop submits lands while it is still asking.
- Every MicHub subscriber hears the same audio: two open questions would both take one "yes". The
  `VoiceConfirmer` turn lock serialises spoken questions; never listen without holding it.
- `Voice::stop` calls `Floor::stop` **before** `interrupt_speech`, so a question being said ends as
  Stop (the `spoken` select is `biased` toward the stop), not as Cut/Unheard with a WONT_DO.
- `record.rs`'s `armed` is a latch: once the Onset quiet has been seen, a short first sound and a gap
  ("o-kay", "uh, yes") still count. It resets only when dropped speech ends.
- `play_from` returns false when the voice failed on any part of the line (`Synthesized::whole`), so a
  half-played question is Unplayed (unheard), never answered.
- 2026-12-22: the window opens at the speaker's **real** end of sound (`Speaker::wait` now waits for
  `sounding_until`, the device's playback timestamp) + `GUARD`, and `record::answer`'s `speaking()` is
  `Voice::is_speaking`, which includes it. That timing is the only thing keeping a late echo of a
  question that ends on yes-words ("Should I go ahead?", "Say 'yes, buy it'.") from being an answer;
  an under-reported Bluetooth latency would weaken it. **unverified by ear.**

- B2 (2026-12-22) **unverified** on real speakers: a hushed question stops mid-word when its card is
  answered (only "never started after the answer" is tested: there is no fake speaker).
- The command table is a table: a program it does not know is "a command I cannot describe simply".
  Add programs in `action/command/{files,software,download,system}.rs` with a row in `tests.rs`.
- `split.rs` drops a backslash outside quotes as the shell does (`r\m` is `rm`), except inside a word
  that is a Windows path so far (`C:`, `\\server`, `.\`, `%USERPROFILE%`, `$env:`), which keeps them.
- A part it cannot describe earns `Warning::Unknown` ("I can't tell what this command does.", High):
  never a plain yes. Wrappers (`action/command/wrappers/specs.rs`) list every option that takes a value;
  an option not in a wrapper's table makes every later word a possible program (warnings of all count,
  the part is Unknown). Add a wrapper there with a row in `review_tests.rs`.
- `is_command_line` is a heuristic on the text: a table program (an everyday word such as `find`/`open`
  only with an option, a path or `&&`/`|`/`>`/`$(`), `sudo`, `VAR=1`, `$X`, a path, or an unknown word
  with options. Residual: a single unknown word with no options typed into a terminal (`frobnicate`)
  is not a command line, so under `confirm = "risky"` its Enter runs unasked (as before B2); its card
  in a terminal still says it cannot be described.
- An interpreter's `-c`/`-e` code is "run a small program" (RunsProgram, High), never read as a line;
  only real shells' `-c` lines are looked into (`bash -lc` too).
- (steps that only look) The window names in `harmless/line.rs` are English launcher names. In another language, or
  with an app not listed, every Enter after typing asks as before.
- The steps say what the assistant did, not what has the keyboard: if he clicks into another window between two steps
  in the foreground, a harmless line could be entered there. Only text that is harmless as a command, a folder path
  or a web address can go that way.
- On the back desk a terminal left open by an earlier task (until the desk stops, 10 idle minutes) makes the next task's
  commands ask again. Closing such apps in `release_task` would lift that; it is not done.
- A page may also take Ctrl+L for itself. Then a plain web address, and nothing else, could be sent to that page.
- **unverified** on the real back desk: that a running Ptyxis, Console or Terminal owns its desktop id as bus name
  (`process::may_be_running`).
- Search words in the address bar, any path typed into a save dialog, and typing after a click still ask. The Enter rule looks
  only at the step directly before: type, look, Enter is not held (unchanged).
- **unverified** on the real desktop: that the owner's request now runs with no question.
- The installer rule reads the model's wording, and a click is judged by nothing else: "Download the installer" on a
  click that runs it is not caught. The list of acting words cannot be complete inside a clause that starts with
  "find" or "download". Known false alarms, on purpose: any other clause beside an installer's name asks ("Click the search box" with
  say "I'll look for the installer", "Press Ctrl+J to check the installer download", "Start the installer download",
  "Check the installer", "Save the installer to my home folder", "Download the Norton Security installer").
- (downloads) A step is known as a download only by its wording, Ctrl+S or an address: a click called "Click the green
  button" that downloads is not asked. "Click Save" and Ctrl+S in an editor ask too, unless he said to save.
- (downloads) "ChatGPT download the ISO" without a comma, and a request with a doubt after it ("…, is it big?"), are not
  consent: one question.
- (downloads) **unverified** with a real live session: the order of transcripts, calls and `response.done`.
- (downloads) His words are read as English. What is not understood ("I need that ISO") is not consent: one question.
- (downloads) **unverified** on the real desktop: his FreeBSD request from start to end without a question.
