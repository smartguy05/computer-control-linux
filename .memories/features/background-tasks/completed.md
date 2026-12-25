# Background tasks: completed

- 2026-12-16: Spike: headless gnome-shell + Mutter RemoteDesktop/ScreenCast on a private bus work without a dialog
  (pointer, keys and PipeWire frames all checked).
- 2026-12-16: backdesk module (process, mutter, desktop, browser), shared `input::{Keys, chord, type_text}`,
  `ScreenCapture::start_default`.
- 2026-12-16: Background queue in the coordinator, routing (prefixes and the "… in the background" suffix), interceptor,
  pause; prompt template; `[background]` config.
- 2026-12-16: `hand_off` tool + report page; `Target::Back` for open_app/open; background tool set.
- 2026-12-16: Overlay v3 (Card, SetBackground, CardResult, BackgroundClicked); bridge split into `overlay/{mod,bridge}.rs`.
- 2026-12-16: Hub, hand-off cards/voice/notify fallback, "show me", "stop the background task", peek window (GTK) with take-over.
- 2026-12-16: Real runs: `ask --background "find the current stable Linux kernel version on kernel.org"` → hand-off with URL
  and report in 28 s; `back shot --app files|calculator` shows the app; kill -9 then restart reaps the desk and Chrome.
- 2026-12-22 (B1): approvals say what they are for. `cc_core::action::about` (About/Stake/Place:
  bounded, redacted, a password never kept, commands in full up to 240), `question::background_review_question`
  and the foreground questions (gist + "To hear all of it, say: what is it", an Explain phrase that reads
  `About::full`), `confirm::review_text` (overlay card, Allow card, panel bar; Peek hint on background
  cards), `background::TaskPlace` (open_app, else `Place::site_of(current_url)`), `UiEvent::BackgroundWaiting`
  (once on, once off), chip words and panel line, the pill's background dot (`look.js`, no protocol bump).
  The start line "Okay, I'm working on that in the background." is said with the default config and the
  eyes-free profile (narrate + background.announce; test in `narrate/tests.rs`).
- 2026-12-22 (B1 review fixes): the panel's bar has Peek for background steps and `PEEK_HINT` is said only
  where a Peek button exists (`confirm::Peek`); `TaskPlace` gives a place only while known to be current;
  a background step's own `say` is preceded by its place; "what is it" uses the stored About and the
  re-ask drops the offer (`question::background_review_reask`); `UiEvent::Confirm` carries `about`;
  the step's own wording is bounded (80) and `shorten`'s length words count inside the bound; the
  submit title names the chord ("Press Ctrl+Enter …"); sign-in wording and credential-looking text are
  "a password".
- 2026-12-22 (B2, owner's second round): a background task says a short confirmation, a plain question
  only when it needs him, and one short line at the end (`background::handoff::end_line`: the summary's
  first sentence, at most 20 words, then "It is in your Downloads folder."); a failure is
  `narrate::BACKGROUND_FAILED`; its steps' own `say` is never spoken (prompt changed to match).
  Commands are said in plain words (`cc_core::action::command`), never read out unless he says "read the
  command"; warnings from the whole command raise the risk. An answered question falls silent at once
  (`voice::Hush`, every answer route, `confirm/hush_tests.rs`). "Show me" shows the result: a file
  (`HandOff::file`, from the hand-off or the newest finished download since the task began,
  `cc_tools::handoff::result`) shown selected in Files (`AppLauncher::show_in_folder`, FileManager1
  `ShowItems`), never opened; buttons "Show the file" / "Open the page".
  Tests: `tests/session_background_speech.rs`, `tests/hub.rs`, `action/command/tests.rs`.
- B2 review fixes (2026-12-22): unknown commands need the explicit yes; wrappers, interpreters, writes
  into startup files and SSH keys, look-alike sites and long file names are said and warned of plainly;
  a typed line is a command by its text; a command's own danger beats the Enter's wording; "read the
  command" works in the foreground; the end line keeps "$212.50" and says the folder once; a task's
  file is its own (its steps downloaded it), the page stays on the card, a download still going keeps
  the back desk's browser; "show the file" / "open the folder" / "open the page" by voice; stopping a
  task by voice says so.
- 2026-12-22 (B3, owner's third round: "Do you mean FreeBSD?" / "yes" / "I'll do this today at 7:06 PM: …" read
  in full). Cause: `route` knows "in the background" only at a request's start or end; his was in the middle, so
  it went to the primary assistant, which asked. Even a marked request would have lost its route there: the
  "yes" is a new primary turn, and `schedule` was its only way to the background, so the model scheduled the
  task a minute ahead, and `narrate::scheduled` spoke the tool's whole message. Now: the `background` tool,
  `workers::Asked`, `BackgroundDoor`, the schedule redirect, `cc_core::spoken` and `ToolOutput::confirm`.
  Tests: `tests/session_background_question.rs`, `workers/asked/tests.rs`, `spoken/tests.rs`,
  `cc-tools` `background` and `schedule/tests.rs`.
- 2026-12-23 (owner: "excessive prompts for things like opening a download folder, checking md5"): a task's typed
  read-only command or folder path no longer waits for him; see spoken-approvals/notes.md.
- 2026-12-23 (owner: "still lots of approval requests", and the pill's "Listening for your wake word..." while it
  works): downloading an installer no longer asks (spoken-approvals/notes.md); the pill's caption while idle or armed
  is "Working on N tasks in the background" (`look.js`; "A background task needs your answer" while one waits), without the wake word. Checked by tests only, not yet on his
  desktop (the extension must be reinstalled for the caption).
- 2026-12-23 (B4, owner: "it did not do it in the background"): the background chosen by context
  (`background.by_context`), one line at the start, "no, do it here". Checked by tests with a scripted model only.
  Tests: core `asked/where{,_doubt}_tests.rs`, `prompt/place_tests.rs`, `tests/background_{choice,by_context}.rs`,
  cc-tools `tests/background_choice.rs`, cc-assistant `tests/session_place.rs`.
- 2026-12-24: lines about one request in a fixed order (CI failed on Linux and Windows in `session_place_back`): the promise, then
  anything of its task; nothing of a task he called off; a question after its step's own line; "Okay." before a report is
  offered; one end for a download. Tests: core `handed_order.rs`, `background_choice.rs`, cc-assistant `session_line_order.rs`, `hub.rs`.
- 2026-12-24 (review of the line order fix): a background end no longer cuts the answer being spoken as it is written, that answer has
  its place in the queue, the same step planned twice waits both times, a Stop between deciding and saying silences, and a second
  task has its own end and card while an earlier one's download goes on. Tests: `session/events_tests.rs`, `approve/told.rs`, `hub.rs`.
- 2026-12-24 (his four reports): natural words for "do it here" and "stop it" at once, the `background_tasks` tool, input on the pill and cards
  refused, installer wording judged by what it does, consent kept by a follow-up. Tests: core `asked/{redirect,stop,follow}_tests.rs`,
  `tests/{background_controls,own_overlay}.rs`, `fetching_things_tests.rs`, cc-tools `background_tasks.rs`, cc-assistant
  `voice/control_tests.rs`, `session/controls.rs`, `tests/session_control_words.rs`, `extension/tests/own.test.js`.
- 2026-12-24 (review of the four reports): a stop never ends another task than the one named, nor all of several; "stop, do it here", split names,
  "back ground", his name anywhere; the tool's numbers are the tasks' own; control phrases while he goes on; none of it in live voice.
- 2026-12-24 (owner: "get better notifications when done"): a download or copy is told when its files are whole, on his own screen too, once, by
  a line, a notification with Open folder and the panel or the card; stopped, stalled and full-disk ends; `wait_for`; `saves_to`. The hub's 2 s poll,
  "still going" and "Your download is done." are gone. Tests: core `transfer_*.rs`, cc-tools `wait_for.rs`, cc-desktop `folders.rs` (real inotify),
  cc-assistant `transfer_words.rs`, `session_transfers{,_background,_desk,_copies}.rs`, `session/events_tests.rs`. Tests only, not yet on his desktop.
- 2026-12-24 (review of that): a first file up to 90 s after the step; a file saved elsewhere, a second try, a full disk behind whole-looking files,
  `wget a b`, copies over old files and links typed in the address bar are told right; his answer beside the download is said at once; nothing is shown
  while the turn goes on; the line waits while our question is said and may be answered; no hostile folder name aloud, no escapes in a
  notification; `wait_for` tells nothing of his other files and does not keep a turn silent for hours; waiting costs nothing. Tests: as
  above, `session_transfers_ends.rs`, `transfers/{group,reply,say}.rs`, `voice/answer.rs`, `app/src/notify.rs`.
- 2026-12-24 (CI red on Windows): his folders are his wherever they are and however they are spelled (`core/src/home/{place,his}.rs`), drives by letter,
  Windows paths in typed commands, no look at another computer's path. Tests: core `his_folders.rs`, cc-tools `wait_for_places.rs`, cc-assistant
  `session_transfers_places.rs`; run on Linux and in the Windows 10 VM.
- 2026-12-24 (review of that): a command's `~/Downloads` is where it says though his were moved, Windows paths in double quotes, `cd /d` and `pushd`,
  `AppData` and hidden folders are refused, a renamed Downloads folder is named once in the end line. Tests: `split.rs`, `transfers.rs`,
  `transfers/place.rs`, `wait_for_places.rs`, `ending.rs`.
