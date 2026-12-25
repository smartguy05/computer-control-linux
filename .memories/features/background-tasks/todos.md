# Background tasks: todos

- [ ] On the desktop after a daemon restart and log out/in (overlay v3): chip, review card waits, hand-off card buttons,
      "show me" by voice, Peek and take-over, idle stop after 10 min.
- [ ] Without the overlay: the notify-send action buttons.
- [ ] (Only where no `FolderWatcher` is wired since 2026-12-24.) Race: `Hub::on_event` calls `handoffs.begin` when the fan-out sees `Started`, but the `hand_off` tool runs in
  the agent. If the hand-off arrives first (an instant model, as in `tests/session.rs`
  `hand_offs_become_notifications_only_when_the_overlay_has_no_cards`), `begin` clears the flag and the task's
  `Reply` is handed off a second time (two cards). Not seen with real models (seconds before the first step).

## B1 (owner's feedback 2026-12-22): say what an approval is for, show that a task runs
Done in code and tests (see completed.md); left:
- [ ] On the desktop (nothing was run there): the gold ringed dot and its breathe beside the chip, the
  card's quoted command and Peek hint, the panel's bar and status line, the spoken question and "what is it".
- [ ] The place is followed from the task's steps (`background/place.rs`): only while known to be
  current, else none. A structural signal would be better: the back desk's focused window (Mutter's
  window list on its private bus) and the focused field's role (AT-SPI `PASSWORD_TEXT`), so neither the
  place nor "is this a password" has to be guessed. Ctrl+Alt+T is taken to open a terminal (GNOME's
  default; **unverified** that the headless back desk honours it).
- [ ] Windows (ccwin) must mirror: `review_text` cards (pass `confirm::Peek::NotOffered` unless its card
  has a Peek button), the background dot while idle/armed with tasks counted,
  `OverlaySink::set_background_text` on its chip, `background_status` in its viewer.
- [ ] **ccwin compile fix when its shared rev moves past B1** (`UiEvent` is not `#[non_exhaustive]`):
  `crates/app/src/transcript.rs`'s exhaustive `match event` needs an arm for
  `UiEvent::BackgroundWaiting(_)` (ignore it, or show the "needs you" line); every `UiEvent::Review { .. }`
  and `UiEvent::Confirm { .. }` it builds (tests included) needs the new `about: About` field
  (`cc_core::action::about::about(&action, previous, None)`, or `Default::default()` in tests); a
  `confirm::PlaceSource` it implements takes `(step, previous)`; `review_text` takes a `Peek`; and
  `UiConfirmer::show_confirm` takes the previous step. Making `UiEvent` `#[non_exhaustive]` would be a
  separate, coordinated change.
- [ ] A "needs you" look on the dot itself (the chip says it in words now).

## B2 (owner's feedback 2026-12-22, second round)
Done in code and tests (see completed.md); left:
- [ ] On the desktop (nothing was run there): the Fedora download in the background end to end (browser,
  not terminal; one question at most; "It is in your Downloads folder."; Show the file selects it in
  Files); Run on a card stops its question mid-word; "read the command" by voice.
- [ ] The download tool (plans.md).
- [ ] **ccwin, when its shared rev moves past B2** (what its binary must change):
  - `cc_core::traits::AppLauncher::show_in_folder` has a default (opens the folder); `WinLauncher`
    should override it with `explorer.exe /select,"<file>"` (through cc-desktop-win's `os`, never
    opening the file), so "Show the file" selects it.
  - `cc_core::testing::LaunchCall` has a new `ShowInFolder(PathBuf)` variant (an exhaustive match on it
    in a ccwin test needs an arm).
  - `cc_tools::handoff::HandOff` has a new `file: Option<PathBuf>` field (a struct literal needs it, or
    `..Default::default()`).
  - `cc_assistant::confirm::ReviewHook` takes a fourth argument, the question's `&voice::Hush`; speak it
    with `Voice::ask_until` (ccwin has no back desk yet, so nothing sets the hook today).
  - `cc_core::action::risk::Danger` has a new `Command` variant (verb "run"); any exhaustive match needs it.
  - Tests asserting "Press Enter to run this command", "Show me" as a button label, or
    "Your background task couldn't finish: …" must follow the new words (`About::what` for a command is
    its plain description; buttons are "Show the file" / "Open the page"; `narrate::BACKGROUND_FAILED`).
  - The viewer/transcript may show `About::warnings()` and the plain words for a command the way
    `confirm::review_text` does (it already uses `review_text`).
  - (review fixes) `cc_assistant::approve::Question` has a new `command: Option<String>` field:
    `crates/app/src/setup/practice.rs` builds one and needs `command: None`.
  - `cc_core::action::command::Warning` has new variants (`GivesAccess`, `Startup`, `UnusualSite`,
    `AddsTo`, `Unknown`); `RunsProgram` and `RunsDownload` now map to `Danger::Command` ("run");
    `Danger::severity` is new. Any exhaustive match or exact warning list in a ccwin test changes.
  - A typed line is a command by its text (`command::is_command_line`), whatever its wording or place:
    ccwin tests that type a command and read it back as text, or expect its Enter at Normal risk, change
    (an unknown command line, `$X`, an unknown wrapper option is High now). `cmd /c` and
    `pwsh -Command` take all the words after them as the line.
  - `Place::site_of` says a non-ASCII or punycode host as `about::UNUSUAL_SITE`.
  - `background::Intercepted` has a new `OpenPage(u64)` variant; a hand-off card with a file and a page
    has an extra `open=Open the page` button; (ccwin has no back desk, so nothing to wire yet). `background::handoff::end_line` moved to
    `background::ending::end_line`.

## B3 (owner's feedback 2026-12-22, third round)
Done in code and tests; left:
- [ ] On the desktop: the FreeBSD request end to end; a reminder's and a scheduled task's spoken line; "what is
  it" after one (the history has the whole text).
- [ ] Live voice: downloads know his words (`session::LiveWords`); give them to its tools too (`Turn::given` is only the consent), so
  `background` works there and `schedule` can tell a task for now.
- [ ] A second background request while one runs is said only when it starts, when he marked it himself
  ("in the background, …"); from the tool he hears "Okay, I'll do that in the background next.".
- [ ] **ccwin, when its shared rev moves past B3** (what its binary must change):
  - `AgentEvent::ToolOutput` has a new `confirm: cc_core::traits::Confirm` field: `crates/app/tests/transcript.rs`
    builds one and needs `confirm: Default::default()` (`transcript.rs` itself matches; check it uses `..`).
  - `cc_core::traits::ToolOutput` has a new `confirm` field (a full literal needs it or `..Default::default()`);
    `Tool::run_for` has a default, but a wrapper around a tool must forward it.
  - `cc_core::schedule::{Job, NewJob}` have a new `title: String` (old `schedule.json` files still read; an older
    ccwin reading a new file ignores it). `cc_tools::schedule::ScheduleTool` has a new `door` field.
  - `narrate::scheduled` is now `narrate::confirmation`; `cc_core::prompt::StepContext` has a new `background`
    field; `cc_assistant::memory::Turned` has `model_worded`.
  - (review fixes) `History::push` takes a third argument, a `session::Exchange`; `Asked::new` takes `&[Exchange]`;
    `spoken::naming` cuts nothing (`None` when the name does not fit); `spoken::fact` and `Job::spoken_name` are new.
    `Confirm` has only `Model` and `Say`. A ccwin match on these must follow.
  - (review fixes) A scheduled task raises a `UiEvent::HandOff` card ("Scheduled task", one `ok=OK` button, id from
    `schedule::CARD_BASE`): its overlay shows it as any card, its transcript may ignore it. Tests that expect the
    apology before "I'll remember that …", or a cut memory or reminder read out, must follow the new lines.
  - Nothing else to wire: `Parts::new` builds the tool and `session::run` connects it. ccwin has no back desk, so a
    task started this way runs on an extra assistant (ids from `HANDED_EXTRA_BASE`), and he hears
    "Okay, I'm working on that in the background.".
  - Its live check's fixed replies (`scripts/vm/fake-model.ps1`) are unaffected, but tests that expect
    "I'll remind you …: …" to be SPOKEN must expect "Okay, I'll remind you …: ….".
- [ ] **ccwin, when its shared rev moves past "steps that only look"** (nothing must change to compile unless it calls
  these): `risk::{risky_review_after, risky_review_in, Step}` are new and the loop uses the first; `risky_review`
  stays. The rules know Linux shells and paths only: under `cfg(windows)` nothing passes, so every Enter after
  typing asks there as before (PowerShell and `C:\` lines need their own allow-list and tests first). The control,
  background and live prompts changed: a ccwin test that pins the old "hard to undo" sentence must follow.
  `control.confirm`'s help text in the settings window changed. `open` now adds "Its window may stay behind another
  one: …" when `AppLauncher::focus_next` is false, and `open_app` says a plain "Launched X" only when `activate` gave
  `Some(false)`: a ccwin test or fake that pins "Opened X" / "Launched X" with other answers must follow.
  `BackDesk::opens_new` has a default (false), `action::notes` names the loop's notes.
- [ ] **ccwin, when its shared rev moves past the installer wording rule**: its pill must say "Working on 1 task in the
  background" / "Working on N tasks in the background" while idle or armed with tasks counted (`background_status`'s
  words without the full stop), or "A background task needs your answer" while one waits, with no wake word. The risk rule comes with cc-core on Windows too (it reads wording
  only): a ccwin test that expects "Download the installer" to ask must follow, and "Open the download" is High now.
- [ ] **ccwin: amend SPEC §5.4** ("Downloads and running downloaded programs are risky"): it becomes "A download he did
  not ask for is asked; running a downloaded program is always asked." (the owner, 2026-12-23).
- [ ] **ccwin, when its shared rev moves past "downloads he asked for"**: `BackgroundDoor::start`,
  `Coordinator::{start_background, submit_scheduled}` take a `risk::Consent` (`download`, `program`), `Job` and `NewJob` have `downloads` and `programs`,
  `Action` has `lets_in`, `live::run_action` takes a `LiveWords`;
  `ccwin` must pass the closure's consent on. "Click Download" and "Click Save" ask now unless the request asked for
  it, and so does `open` on a file's link: checks with fixed model replies must follow.

## B4 (owner's feedback 2026-12-23): the background chosen by context
Done in code and tests (see completed.md); left:
- [ ] **On the desktop, with a real model (unverified)**: scripted tests cannot show whether it picks the background as he
  expects. "Find and download the latest FreeBSD ISO" with nothing open, then with freebsd.org open; "download the
  correct version from this page"; "check my email" (must stay on his screen); "no, do it here" right after the line.
- [ ] The picture alone tells what is open: `Desktop::focused_app` or a window list from the extension would help.
- [ ] Live voice does not choose (it has no `background` tool).
- [ ] **ccwin, when its shared rev moves past B4**: `AgentSettings`, `SystemPrompt` and `BackgroundConfig` have a new
  `by_context` (full literals need it); `cc_tools::background::start_now` takes a `title`. It has no back desk, so nothing is ever chosen and requests stay on his screen;
  only "in the background" in his own words starts an assistant beside him, as before.
  Its config may say `by_context = true` (the default): that alone changes nothing. When ccwin gets a back desk
  (`Host::back`), the choice comes on with it, and its docs and settings help must say so. Its settings window shows the
  new switch (shared schema): say there that it needs a back desk, or hide it until then.
- [ ] **ccwin, for the review fixes**: `AgentEvent` has a new `Carried { worker }` (a match without a wildcard needs an arm;
  treat the turn's prompt as not his words), `Coordinator::bring_here` takes `asking`, `BackDeskLife` has `ready` and
  `could_not_start` (with defaults), `traits::is_page_file` is new. A Windows back desk must refuse signed-in apps itself.
- [ ] A task taken back while its Chrome downloads leaves a `.crdownload` in Downloads. It is not deleted: it cannot be told
  from a download of his own browser.
- [ ] The back desk refuses signed-in apps it is asked to open, not ones started from a terminal or by a link in an app there.
- [ ] The refused apps, a failed start and the closed browser are **unverified** on his desktop (mocks only).
- [ ] **ccwin, when its shared rev moves past the line order fix**: `AgentEvent` has a new `Handed { worker, task }`, sent just
  before the `ToolOutput` of a tool that started a task (a match without a wildcard needs an arm that does nothing:
  `transcript.rs`). `Coordinator::{told_end, was_called_off, call_off_running, keep_off_screen}` are new; the shared session calls them.
- [ ] The "show this hidden app?" card (`UiConfirmer::show_reveal`) does not wait for the events before it, as step cards do: a late end of
  the turn before could take it down. Seen in the code, not fixed.

## His four reports of 2026-12-24
- [ ] **He must reinstall the extension and log out and in** (`scripts/install-extension.sh`): only then are the pill and the cards guarded.
- [ ] Until then the model can press Run on a background step's card. A stopgap in the app (ignore an approval that arrives from the
  overlay while the model's own click is under way) was not built: ask the owner.
- [ ] **ccwin, when its shared rev moves past these**: `Voice::recognise_controls` is wired by the shared session; nothing to do.
  `workers::{stops_the_background (text and the tasks' requests), is_plain_answer, BackgroundTask}`, `BackgroundDoor::connect_tasks` and `privacy::OVERLAY_NAME` are new. The
  `background_tasks` tool comes only with a back desk, which ccwin has not. Its guard already refuses input on its overlay
  (`overlay:`). The prompt has a new line about the assistant's own controls (`templates/own_controls.md`). Its checks that expect "Open the installer
  downloads" or "Show the installer" to ask must follow.

## Told when a download is really done (2026-12-24)
- [ ] **On his desktop (unverified)**: Chrome and Firefox, on his screen and on the back desk; a copy in Files (the model must give `saves_to`); Cancel in
  the browser; the notification's Open folder; with a real model, that it ends its turn without looking at the progress.
- [ ] Ask the owner: a plain Stop also ends the wait for a background task's download (it is then never told), while a
  background task that still works goes on.
- [ ] A program the task started finishing is not told: nothing holds its process (`gio launch`; `Tool`s return no pid).
- [ ] **ccwin, when its shared rev moves past this** (exact):
  - Implement `cc_core::traits::FolderWatcher` in cc-desktop-win (FFI in `sys/`): `ReadDirectoryChangesExW` with
    `ReadDirectoryNotifyExtendedInformation` on each folder (`FILE_LIST_DIRECTORY`, all share modes, overlapped), filter
    `FILE_NOTIFY_CHANGE_FILE_NAME | DIR_NAME | SIZE | LAST_WRITE | CREATION`, `bWatchSubtree` TRUE but events below folders that were there at the
    beginning dropped. Begin to watch BEFORE listing `there`. The contract is in `core/src/traits/folders.rs`:
    - `FILE_ACTION_ADDED` → `Created`; `RENAMED_OLD_NAME` + `RENAMED_NEW_NAME` (one after the other) → `Renamed`; `REMOVED` → `Removed`, or `Left` when the
      file only moved to another folder: the record's `FileId` still opens (`OpenFileById`, `FILE_READ_ATTRIBUTES`, all share modes).
      Without that a download saved into another folder would be told as stopped;
      `MODIFIED` → `Grew` when the size differs, at most once a second for each file.
    - Windows has no "closed after writing": after `ADDED` or `MODIFIED` try, once a second while it is quiet, to open the file with
      `GENERIC_READ` and `FILE_SHARE_READ | FILE_SHARE_DELETE` (no write sharing: a writer is noticed; delete sharing: the browser's rename or removal
      meanwhile still works), close it at once and read nothing. Never a name for which `transfer::is_partial` holds: that is not finished
      however still it is. `ERROR_SHARING_VIOLATION`: still written; success: `Closed`, also for a file that was there and was written over. The trait's docs allow this opening. A file moved in from elsewhere is `ADDED` alone: the same test gives its `Closed`.
    - Its size from the directory entry lags while a file is open: ask the file (`GetFileInformationByHandleEx`, a handle with
      `FILE_READ_ATTRIBUTES`). `Seen::made` is the creation time, but a name reused within 15 s inherits the old one (file tunnelling): take the
      later of creation and last write for a file whose creation is older than its folder entry's change time. `Seen::changed` is the last write.
    - Zero bytes returned = overflow: list again, as `Teller::take` does. Skip reparse points. Dropping `keep` cancels the I/O (`CancelIoEx`).
    - `free_space`: `GetDiskFreeSpaceExW`, the bytes free to the caller.
  - Wire it in `crates/app`: `Parts::new(..)?.with_transfers(TransferHost::new(Arc::new(..)))` for `run` only, not for `ask`. Without it nothing
    changes: every end line is said at once, no `wait_for`, and the prompt is as it was.
  - `Shell::notifier` is now also used with cards: ccwin passes `None` or must show a toast with one button (`folder=Open folder`). Its
    `AppLauncher::show_in_folder` must select the file and open nothing. The body is plain text with `&lt;` and the like for markup: undo that
    for a toast. `notify` is dropped at quit and after an hour: let go of the toast's handler then.
  - **Windows paths** (done here 2026-12-24, tested in the Windows 10 VM with the made-up watcher; nothing to add in ccwin but what is said below):
    - `Path::canonicalize` gives `\\?\C:\…`, and `Path`'s `==`/`starts_with` take that, other letters (`c:\users`) and a link for other places.
      Compare folders only with `cc_core::home::{is_within, is_named_in, is_same_name}`. `HisFolders::new(home, downloads)` says which are his and how they are called:
      Downloads, Documents and the like where Windows has them (the known folders: another drive, OneDrive), with his real home folder.
    - `TransferHost::new` finds the Downloads known folder and `~\Downloads`; `~/Downloads/x.iso`, which the model writes, is looked for where Downloads are now
      (`HisFolders::at`); in a typed command it is the folder it says (`as_written`): `wget -P ~/Downloads` makes a new one in his profile.
    - Nothing in `AppData`, or in a folder Windows hides, is followed or waited for (`cc_tools::wait::is_a_programs`), also not `%TEMP%`: the line is said at once.
    - The folders given to `FolderWatcher::watch` are canonical (`\\?\C:\…`) and each comes once. **The watcher must name its files by the folder it was given**
      (`folder.join(name)`), in the letters the disk has: events are compared with that name.
    - Drives are the letters other than Windows' and his profile's. A letter for a network folder is not followed (its real name is `\\?\UNC\…`), nor is `\\server\share`:
      a copy there is told as before, at once. Paths a model writes go through `home::is_local` before anything looks at them, or the server gets his sign-in.
    - `AppLauncher::show_in_folder` and `open` (the notification's button, the card's Show the file) get such `\\?\C:\…` paths too: `explorer.exe /select,` probably takes
      only `C:\…`, so `WinLauncher` must take the prefix off (**unverified**).
    - A typed command that names no folder has his profile folder watched: `NTUSER.DAT` and its logs there are left out.
    - Understood in typed commands: `D:\…`, `D:/…`, `\\server\…`, also in double quotes with spaces; `cd /d`, `chdir`, `pushd`, `popd`.
    - Not understood in typed commands yet: `Copy-Item`, `Move-Item`, `robocopy`, `Expand-Archive`, `Invoke-WebRequest -OutFile`, `$env:USERPROFILE\…`, `%USERPROFILE%\…`, `Set-Location`,
      and a quoted path that ends in a backslash (`"D:\iso\"`: a POSIX shell takes the last quote as escaped, cmd and PowerShell do not; what follows is
      then read as part of the path).
  - **`wait_for` on Windows**: its failure in CI was the paths, not the time. The 90 s, the settle time and the 20 ms for file times (`CLOCK`) held in the VM.
    To look at with the real watcher (**unverified**): Windows' ordinary clock is up to 16 ms coarse (within the 20 ms), a FAT stick keeps
    write times to 2 s, and a name used again within 15 s inherits its creation time (above).
  - Compile: `Action` has `saves_to`, `BackgroundConfig` `tell_when_done` and `stall_minutes`, `SystemPrompt` `watched` (full literals);
    `Hub::{on_speak, poll_downloads}` are gone. Its settings window gets both entries from the shared schema: say there that they do nothing until wired.
  - `ccwin`'s hidden-window and lock rules are not touched: the watcher sees no window and no content.
