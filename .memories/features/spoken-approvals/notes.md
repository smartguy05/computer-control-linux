# spoken-approvals: Notes

> SPEC §4 (ccwin repo) and §5.4. Pure half in cc-core (phase C6a); the voice confirmer in cc-assistant is part 2.

- Files: `core/src/action/risk/{mod,level,words,money,context,commit}.rs` (Risk, Danger, risk_level,
  risky_review; context = clauses, looking verbs, card forms, bare "Run"; commit = "order", "check out",
  typed amounts, bare buttons, "let … control"; money = the money word lists),
  `core/src/session/approve/{mod,words,normal,step,heard}.rs` (Answer, interpret, interpret_for, step_verbs,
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
- `interpret` order: empty → Unclear; stop phrase anywhere (or "enough" alone) → Stop; whole Repeat phrase
  → Repeat (before the no-words, so "I didn't catch that" asks again); any NO word or WAIT phrase anywhere →
  Skip; whole Explain phrase → Explain; whole utterance affirmative (grammar of YES / AGREE / VERB+object /
  GLUE / JOIN), only words and ordinary punctuation (no '?' of any script, no emoji or symbol), ≤ 12
  words, not ending on JOIN ("and", "then") or on a filler ("yes, um") → Run (High also needs a YES word
  and one of the step's own, non-neutral verbs); else Unclear.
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
- Explain: "why", "which one", "what will happen", "what do you mean" (whole answer only). "why not" → Skip
  (a colloquial yes, but it holds "not" and a no-word always wins; the fuzz property depends on it).
- Repeat also: "I didn't catch that", "I didn't hear you/that", "I didn't get that", "I can't hear you",
  "say again" (whole answer, checked before the no-words). "no, say again" is still Skip.
- Two-word sounds join only across one space or hyphen ("uh huh", "mm-hmm"); "Uh... huh", "Hm, hmm.",
  "mm. hmm" stay apart (pondering + a confused "huh" → Repeat/Skip). "hm" is hesitation like "hmm", and
  "hm hmm" is not joined. An answer ending on filler ("yes, um", "okay, well") is cut off → Unclear.
- More yes at Normal: "aye", "alrighty", "okey dokey", "yes indeed", "yes ma'am", "you bet", "by all means",
  "sounds good to me", "fine by me", "that works (for me)", "yes go"/"okay go" ("go" only after a yes-word:
  bare "go" may be a misheard "no"). Bare "right", "yes right", "yeah right" stay Unclear (sarcasm).
  Stop: "halt", "that's enough", "enough" alone ("good enough" → Unclear). Wait (Skip): "one moment",
  "just a second", "one sec", "a minute", "give me a second".
- High: only yes-word + the step's own verb (+ "it/them/that", "them all", "pay for it") runs: "yes, buy it",
  "yes buy that", "yes go ahead and pay". "yes, continue", "yes, confirm", "yes, go ahead", "yes, do it",
  "buy it", "yeah" → Unclear + `needs_explicit_yes_for` (the re-ask). Judgement: a neutral word does not show
  the user heard what the step does, so it is not as safe as the verb. `interpret` alone never Runs at High.
- A verb for another action is never a yes: "yes, delete it" / "show it" to a purchase, "delete it" to a
  send → Unclear. `step_verbs`: High = its Danger's synonyms (purchase: buy/purchase/order/pay; money:
  send/transfer/wire/pay; deletion: delete/remove/erase; software: install/run; remote: allow/accept);
  Normal = verbs named in message/say, type/enter for typing, send/submit for the Enter after typing.
- Objects: High only "it/them/that"; Normal also determiner + one known noun that the step itself names
  (`step_verbs` adds the NOUNS in message/say, with their family: email/mail/message/letter/reply/…,
  photo/picture, file/document, item/order). "send the photos" or "send the money" to an email step →
  Unclear. "yes, buy the cheaper one", "yes send it to John" → Unclear; "…instead", "yes but only if…" → Skip.
- Everyday: "mm hmm", "uh huh" (joined before filler stripping), "that's fine", "fine", "all right",
  "please do", "go for it", "sure thing", "yes sir/dear" → Run at Normal, never explicit enough at High.
  "nope", "nay", "uh uh", "nuh uh", "cant/wont/isnt", "don t", "leave it", "I'll pass", "decline", "pause"
  → Skip. "uh huh?" → Unclear (question).
- High-risk words: "order" (`commit::orders`) is High ("Click Order", "the Order button") unless it is an
  arrangement ("sort order", "in order", "the order of the slides", "your order") or a page ("order
  history/details/status/date/number"); "orders", "reorder", "display" are not purchases. "payments" and
  "purchases" are High ("Make payments", "Confirm purchases"). Looking verbs (open, view, show, go, see, find,
  track, sort, …) make the nouns payment(s)/purchase(s) and "order" Normal in that clause. "check out" is a
  purchase only alone or before now/cart/basket/with/… ("Check out this video" is Normal). Commit phrases are
  High: pay now, place order, complete purchase, check out/checkout, subscribe, donate, free trial, book
  now/it, confirm/complete booking, confirm/submit bid, place bid, start trial, try free, give now, tip the
  driver, top up, add funds/money, withdraw, sell/swap/convert with money words (or as a bare button), send
  with gift card/Zelle/Venmo/Cash App/PayPal, renew, reserve, rent, upgrade to. A price on a button is a
  payment. Going on after typing a number → Money only with money context: a money shape (£500, 12.50,
  1,250), typing wording about money ("Type the amount"), or a next step that moves money (Send, Transfer,
  Pay); a zip code, year or code then Enter/Continue is Normal. After typing into a card form field
  (message names card/CVV/expiry/security code/billing/sort code/IBAN) → Payment. SmartScreen "Run anyway",
  a bare "Run" button, UAC ("allow this app to make changes", "User Account Control"), downloaded
  program/installer/app, Add to Chrome/Firefox, Add extension, Keep anyway, Run setup, setup file,
  Teams/Zoom "give/allow/request/full control", "let/allow … control", share (your/my) screen, remote
  session → High. Wiping: reset this PC, factory reset, reset + pc/phone/device/settings, a bare Reset or
  Format button, format + drive/disk/usb/…, delete/erase/wipe + drive/disk/volume/partition, remove/clear +
  everything/data, clear browsing data, delete/close account, "delete 40 photos" → High.
- Card numbers: issuer prefix + that issuer's length + Luhn (Visa 4: 13/16/19; MC 51-55 and 2221-2720: 16;
  Amex 34/37: 15; Diners, JCB, Discover, UnionPay, Maestro, RuPay ranges). IMEIs and Luhn-valid order numbers
  pass. Groups are joined only in printed card shapes (4-4-4-4, 4-4-4-4-1..3, 4-4-4-1, 4-6-5, 4-6-4) or one
  unbroken run, so a phone number + ZIP ("602-555-1236 85001-1234") is not a card. Split over steps: see
  gotchas.
  Typed prose before Enter ("how do I install Python") is Normal; only commands (winget/apt/pip install,
  rm -rf, `| sh`, .exe/.msi) and remote-access names are High.

## Part 2 (C6b): how it is built
- Files: `assistant/src/approve/{mod,hearing,voice_hearing,scripted,window,record,dialogue,explain,floor,
  background,confirmer}.rs`, `assistant/src/voice/approval.rs` (ask_aloud, approval_answer, stopped_cue),
  `assistant/src/session/approvals.rs` (which confirmer), `confirm/{mod,card}.rs` (raceable cards,
  `only_background_step` keeps a background review's step and previous for the interceptor).
- Mic sharing: one MicHub; the approval listens on its own subscription while `Floor` is open; the
  hands-free loop's gate (`voice/ears.rs`, `Voice::gate`) resets its detector and VAD while open (no
  wake, follow-up or command); the interceptor holds back every submit while the floor is asking (a
  stop sends StopAll). Voice owns the Floor (`Voice::floor`); the confirmer and interceptor share it.
  Spoken questions take turns (the confirmer's turn lock); the Stop key ends them (`Floor::stop`).
- Background "stop" (≤ 6 words, `background_reply`) is Stop for that step. A short unclear reply with a
  yes in it ("yes, delete it", "yes?") is asked again (`NOT_CAUGHT` + the question), never a request;
  the "to be sure" question (`Reply::ToBeSure`) is asked once per step (the interceptor remembers the
  id), and the next bare yes is Skip. Lines over 6 words are never
  answers (they are new requests). `background::approval` (the loose yes/no matcher) was removed.
- Mutation-checked in C6b: admits boundary, Onset `>=`, discard_until's final drain, record's run onset and
  speaking reset, explicit re-ask once, repeats not using retries, the repeat cap, silence artefacts,
  timeout never Run, `both` card first / Unheard leaves the card / withdraw, review seconds 0, stop hook,
  background delegation, withdraw forgetting the answer, interceptor floor check, background risk,
  session wiring and `wanted(Card)`. `biased;` in discard_until is an equivalent mutation (the drain
  after the sleep covers it).
- Review-fix round (C6b) mutation-checked, all killed: no turn lock, live countdown back, no stop while
  asking, Cut as Unheard, yielding while only asking, no discard in `listen_on`, no tone wait, latch
  undone, Unheard under both as Run, no asking guard, no yield to an open floor, a wrong listen window,
  `Voice::stop` not stopping the floor, partial synthesis as whole, no UNHEARD notice, unclear yes as
  NotAnAnswer, "to be sure" not once, the panel's DismissCard ignored.

## Part 2 API (C6b, fixed by the red tests)
- cc-core: `session::Ask { worker, action, previous, reason, risk }` (`Ask::new` works out the risk) and
  `Confirmer::{confirm_step, review_step}(Ask)`, defaulting to `confirm`/`review`; `input.rs` must call
  them (`tests/ask_context.rs`). Every old confirmer keeps working unchanged.
- cc-assistant `approve/`: `wanted(cfg)` (Card | Voice(by) | CardInLive + `LIVE_NOTICE`); `Hearing`
  (`say` → `Played::{Whole, Cut, Unplayed}`, `listen(window)` → `Heard::{Said, Nothing, Failed}`,
  `stopped`),
  `VoiceHearing` (real, over `Voice`), `ScriptedHearing` (tests: `answers`, `heard`, `held` + `release`,
  `no_speaker`, `cut_off(n)`, `speaking_for(d)`, `watching(floor)`; records `says`, `windows`,
  `most_listening`); `window` (GUARD 300 ms, `opens_at`, `discard_until`, `Onset` + QUIET_FRAMES);
  `listen_on` (the real listener's order); `Question::{step, reveal}`, `Rules::from_config`, `converse` → `Spoken::{
  Answered(Decision), Unheard}`, MAX_REPEATS 3; `explanation` (fixed line); `Floor` (`asking`/`open`/`stop`/`stops`);
  `background_reply(text, step, previous, sure_asked)` → `Reply::{Answer, AskAgain, ToBeSure,
  NotAnAnswer}`; `startup_notice` (`LIVE_NOTICE`, `VOICE_OFF_NOTICE`); `UNHEARD_NOTICE`; `VoiceConfirmer::new(cards, ui,
  hearing, by, rules, floor)` + `on_stop(hook)`.
- `UiConfirmer::{show_confirm, show_review(seconds), show_reveal, withdraw}` → `confirm::Card { id }` +
  `answer()`, so `both` can race a card. `Parts::hearing` overrides the voice in session tests.
- Decisions taken in the tests: under `voice` the question is a `UiEvent::Notice` caption, no card;
  under `both` a review card has `seconds = 0`; Unheard under `both` leaves the card to decide; silence
  artefacts and timeouts are Skip, not retried; the explicit re-ask uses no retry, and a second bare yes
  is Skip; Repeat/Explain (and a cut-off question) use no retry but are capped together; while a
  question is asked the interceptor holds back anything submitted except a stop; a background "stop" is `Decision::Stop` for that step.
- 2026-12-21 (C7): spoken adjustments ("talk slower", `voice/adjust.rs`) sit in the interceptor after the floor check: never taken while a question is asked (`tests/session_voice_commands.rs`). A spoken stop and StopAll share one stopped tone (`stopped_cue` dedupes). See `../eyes-free/`.

## B2 (2026-12-22): commands in plain words, and an answer that silences its question
Judgement calls, made on the owner's feedback ("it read out the whole command for approvals instead of
saying what the command does"; "after clicking approve it still continued to read the long command"):
- **A command is never read out unasked.** `cc_core::action::command::describe` (a fixed table, pure,
  table-tested) says what it does in one short sentence; `About::gist` is that sentence, `About::full`
  its detail (what, where from, where to), `About::command` the command itself, read only after "read the
  command" (`question::is_read_command`; offered by "what is it": `OFFER_COMMAND`). The card keeps the
  plain words as its title (large) and the exact command under its warnings, for a helper. This reverses
  B1's "a command in full up to 240": the tests that required it were changed and say so.
- **Danger comes only from the whole command**, never wording: `Warning` (deletes, erases a disk, runs a
  download, admin rights, software, starts a program, outside his folders, permissions, overwrites,
  restarts, closes programs) from every part of a chain, pipeline, subshell, substitution, `sh -c`,
  `su -c`, `xargs`, `find -exec`, redirects and `tee`; relative paths count as his own until a `cd`
  goes elsewhere; a path from a variable or substitution counts as outside. Warnings are always said and
  shown (also past "and N more steps"). `Warning::danger` raises the step through the existing types:
  deletions → `Danger::Deletion`, software/downloads run → `Software`, the rest → the new
  `Danger::Command` ("yes, run it"); `Overwrites` is said but stays Normal. In `risk::danger` the whole
  command is a fallback after every older check (so a card form's Enter stays a Payment), and a
  deletion it finds wins over the listed `Software` (`dd` onto a disk is "delete").
- **Unknown is said as unknown**: "a command I cannot describe simply" with its warnings, never the
  model's or a page's words. **No independent explainer model** for unknown commands: another model's
  sentence could still make a step sound harmless, it adds latency and a key to a question he is waiting
  on, and the plain fallback plus the fixed warnings already fail safe. Revisit only with the rules in the
  owner's brief (only the quoted command, bounded answer, never able to remove a warning or lower risk,
  off without a key, fast timeout, a fake in tests).
- A command's question omits its place ("in Terminal" means nothing to him) and offers no "what is it"
  (`has_more` is false for commands: short). Normal-risk background questions end "Shall I let it?".
- A background step's own `say` is never spoken (the model, and the page it reads, must not choose the
  words he hears before he approves); the background prompt says so.
- **Hush** (`voice/hush.rs`): every background question, and its repeats from the interceptor, is spoken
  with its card's `Hush`, silenced by `UiConfirmer::answer`, `stop_where`, `withdraw`, a failed send and
  the step's future being dropped (`SilenceOnDrop`). A silenced line never starts; one playing stops and
  clears only its own audio (it holds the speech queue). The foreground `both` race no longer bumps the
  speech generation when the card wins: a question still waiting its turn is dropped without cutting off
  the line that is playing.

## Steps that only look (2026-12-23)
- The owner's report: a background download asked before opening the Downloads folder and before a checksum. Cause:
  any Enter right after typing was held (`SUBMIT_REASON`), whatever was typed, and the prompt let the model flag
  anything "hard to undo" without saying what not to flag.
- `risk::risky_review_after(action, steps)` (used by `plan()` and `approval()` in `session/input.rs`) lets an Enter go
  only when (1) `harmless/line.rs` proves the place and that its line was empty: Terminal, FilesLocation or
  AddressBar, from the tool outcomes "ok: Launched X" / "ok: Switched to X, which was already open" (not a terminal) /
  "ok: Opened URL" and Ctrl+L;
  and (2) `command/readonly/` accepts the text for that place. Then the flag, the wording and the danger still count.
- `readonly/lex.rs` is on purpose not `split.rs`: that one finds as many commands as it can to warn about, this one
  refuses whatever it does not understand completely.
- To allow a program: a row in `readonly/tools.rs` with only options that cannot write or run, a row in `LOOKS` and its
  dangerous options in `STILL_ASKS` (`readonly_tables.rs`). It must be known to `describe` too (a test checks).
- After Enter the terminal's line counts as empty only if the line was read-only or a one-job program
  (`returns_to_the_prompt`): not after `python3`, `sudo`, `alias`, or an opener (its window takes the keyboard).
- Review fixes (2026-12-23), each a way half a line could be sent with a harmless one behind it: a terminal opened a
  second time, or any window opened while typed text was left somewhere, is unknown; Ctrl+Alt+T and Ctrl+S prove
  nothing ("ok" only says the chord was sent), so the save dialog's place is gone; the "(paused)" note
  (`action/notes.rs`) makes the place unknown, also for a take-over that began and ended within one step
  (`CancelFlag::taken_over`); another assistant on the same desktop turns the rule off for the turn (`share_desktop`,
  kept until the turn ends, since what it typed outlives it).
- `open_app` says "Launched X" and no more only for a window it knows is new: on his desktop the extension said the app
  had none and will raise it; on the back desk `BackDesk::opens_new` (not launched since that shell started, and its
  bus name not owned). Apps on the back desk outlive their task (`gio launch` exits, the app stays), so a second task
  within the idle time that opens the terminal again asks.

## Wording that only names an installer (2026-12-23)
- Why: his background FreeBSD download asked three times, all "high risk (install)", because the model's
  explanation held the noun "installer" ("Find the … installer", "Download the … installer ISO", Ctrl+J "Check the
  … installer download progress").
- `risk/fetching.rs` (`only_fetches`; `fetching/clauses.rs` splits, `fetching/lists.rs` holds the words): the nouns of
  `words::SOFTWARE_FILES` count for nothing when EVERY clause of message and say starts with a looking/fetching verb and
  holds no acting word. Unknown verb, no verb, "it" after an unknown word, "to" + an unknown word, an unlisted "-ing"
  word: High. After a comma or "and" only platform and computer words may follow without a verb.
- Decision: `words::names_program` (.exe, .msi, .deb, …) is NOT relaxed. it stays High, also inside an
  address (`names_program_anywhere`): such a name is often the label of the file itself. Words for remote access, money and deletion win as
  before; "Download the AnyDesk installer" is now `RemoteAccess` ("yes, allow it"), no longer `Software`.
- Superseded the same day for the download itself: see "Downloads he asked for" below.
- Second pass (`fetching_doubt_tests.rs`): browsers' words for a flagged download, "go to" only a known place, "save
  to" only a usual folder, "check" only a download or "whether", "download" + "of/notification/…" is the noun, a
  double click is never relaxed; "-ing" openings of `say`, "show … progress", sizes and "its checksum" are let go.
- Keys: only `QUIET_CHORDS`, and never right after typing (Ctrl+J is Enter to a terminal).
- New High: "Open the download" (its page or folder is Normal).

## Downloads he asked for (2026-12-23)
- The owner: "it's fine to ask if it's ok to download a file but if I specifically asked to download a file I have
  already given implicit consent. I should only be asked if I haven't given that consent". The rule: `docs/ACTIONS.md`.
- One notion of his words: `workers::Asked`. `wants_download` reads them with `asked/download.rs`, closed in doubt.
  A model-worded worker (`is_model_worded`) has none; its consent is `Turn::given` (`Agent::run_task`).
- Scheduled task: consent is what he said when he scheduled it (`Job::downloads`), not the job's text. He asked for
  that download then, and nobody may be there at night to answer; the text is the model's, so it cannot say so.
- `open` on a file's link is asked too (else background.md's own advice was a way round the rule).
- "Any his words" that name a remote-access tool end the consent, also in a question he answered or the task's text.
- Against SPEC §5.4 (the phone scam). A program's DOWNLOAD unasked with his consent: the caller makes him say it, so
  his words prove little. Kept because the harm needs the run, which is always High ("yes, install it"), because
  known tools never pass (`risk/remote.rs`), and because a question he answers with the caller on the line adds
  little: he has just said the same words. The path left open: "download the program" for a tool no list knows, from
  a page that names none; the file is saved silently. "The program HE told me about" is not consent.
- `confirm = "every"` still shows a consented program download as High (`Ask::new` does not know the consent): stricter.
- The foreground card counts down like every review (`review_seconds`) and then runs; by voice silence is a no.
- Review round (tests: `download_doubt_tests.rs` in risk and asked, `core/tests/download_yes.rs`, `live_words.rs`):
  - Consent is two facts: `download`, and `program` (he asked for a program). Else "save this picture" let a fake
    "Download PhotoViewerSetup.exe" through. "It" is a program only when his other words name one; "download VLC" (a
    name, no "the") is taken for one. Not caught: "Download the installer" with an ISO or a picture asked for, since
    the steps of his own FreeBSD request call the ISO an installer.
  - His yes to "Should I download this file?" lasts for that download (`Approved`): saves and unnamed steps, no other
    file name, never a program. The card's countdown running out counts as the yes too: `Decision` cannot tell them apart.
  - Remote access is `Danger::RemoteAccess` for every step that fetches, by `Action::lets_in` (skipped by serde, set in
    the loop): the risk is worked out again in five places from the action alone, so the fact must travel on it. The
    price: saving a letter ABOUT AnyDesk needs "yes, allow it".
  - `open` on a program's link is High (Software) like a click that names one; it was Normal.
  - Live voice: `LiveWords` counts nothing he said before from when he starts to speak until the transcript is here,
    nor after an answer; so a late transcript costs a question, never a wrong download.

## Judged by what it does to the file (2026-12-24)
- Why: the list of looking verbs met a new harmless wording every day ("Check the latest … installer images", "Open the … installer
  downloads"). Now a mention of the file is the file, perhaps the file (one image, one download), or a place about it, by the words around it
  (`fetching/about.rs`), and only acting words count against a place. The old rule (`only_fetches`) stays for the file itself.
- Rows that changed from High to Normal: "Show the installer", "See the installer". No other must-stay-High row changed.
- "Click the installer link" is a download for `download::fetch_of`, so it asks when he asked for none.
- (review) The open verbs let "Open the file in the installer folder" and "Click Upgrade on the installer page" through. What is clicked must be a
  place itself now (`about.rs` `is_on_a_place`; lists in `about/lists.rs`), and a link in the browser's downloads is the file.
  Not done: "View the installer" or an unknown noun ("the installer foo page") as Normal; they ask.
