# Action protocol

For each step the model replies with **exactly one JSON object**. Surrounding prose is ignored, and the
first balanced `{…}` is used (`core/src/action/parse.rs`). A reply with no JSON is treated as
`{"action":"done","message":<the text>}`.

Coordinates are **fractions of the screenshot** from 0 to 1, with the origin at the top left. The
screenshot spans every monitor shared for input, laid out as in Settings › Displays, and each point
goes to the monitor under it. After `look` it shows one monitor, and fractions are of that monitor.
What is drawn for the user (`AgentEvent::Highlight`, `Annotate`, `Planned.at`) is converted to
fractions of the whole desktop first (`Desktop::shown`).

| action | fields | effect | needs `allow_actions` |
|---|---|---|---|
| `done` | `message` | final answer to the user (spoken in voice mode); empty after a visible desktop task, so nothing is spoken | no |
| `point` | `x`,`y`,`message` | show a spot on the preview and end the turn | no |
| `highlight` | `x`,`y`,`width`,`height`,`message` | show a rectangle and end the turn | no |
| `annotate` | `shapes` (1–12), `message` | draw several marks at once and end the turn (see below) | no |
| `look` | `monitor`: a number from 1 (leftmost), or `"all"` | the following screenshots of this turn show only that monitor, at full detail; the turn goes on. Each request starts with all monitors | no |
| `click` | `x`,`y`, optional `button`: left/right/middle, `double` | move and click | yes |
| `scroll` | `x`,`y`,`pixels` (positive = up, \|p\| ≤ 1200) | move and scroll (~100 px per wheel step) | yes |
| `type` | `text` (≤ 4000 chars; `\n` and tabs allowed) | enter Unicode text: short plain text is typed, long, multi-line or non-ASCII text is pasted (see below) | yes |
| `key` | `text`: chord like `ctrl+l`, `super`, `alt+f4`, `shift+tab` | press a key chord | yes |
| `tool` | `name`, `args` (object) | run a tool; its output goes back to the model | no |

Shapes for `annotate` (`core/src/action/shape.rs`; labels are cut at 80 characters):

| `type` | fields | drawn as |
|---|---|---|
| `arrow` | `x`,`y` (tail), `to_x`,`to_y` (head, at the target), optional `label` | an arrow; the label sits behind the tail |
| `label` | `x`,`y` (top left), `text` | floating text |
| `box` | `x`,`y`,`width`,`height`, optional `label` | a rectangle, like `highlight` |
| `point` | `x`,`y`, optional `label` | a dot |

They stay until the next request, or a minute. An overlay older than v4 shows each as a highlight.

With more than one monitor, each step's message lists them, e.g. `Monitors: monitor 1 (1440×900, left,
primary); monitor 2 (1920×1080, right). The screenshot shows all of them.`

Any action may carry `"say"`: one short line (≤ 160 characters, longer is cut) spoken as the step
starts. The model uses it before work the user can't see ("Checking tomorrow's weather.") and as a
first-person summary on the first step of a multi-step task. `assistant/src/narrate.rs` speaks it: only the
first `say` on an input step per turn, each tool's first one, and a generic line for unseen tools that
have none. A turn that announced itself and acted but ends with an empty `done` gets "All done.". On a
`review` step, `say` must be a yes/no question that names what will happen ("Should I send the email
to Sarah?"): it is the question asked aloud for a background task's review now, and for every step
with spoken approvals (`control.approve_by = "voice"`, SPEC §4). The schema itself is unchanged.
A click, key, `type` or tool step may carry `saves_to`: the folder (`~/Backup`, a drive's) into which it starts a
download, a copy or unpacking, when its other words may not show that. The app then watches that folder and tells the
user when it is really done (`cc_core::transfer::starts`; ARCHITECTURE "When a download is really done"). It allows
nothing and asks nothing; a folder outside his home folder and his drives is not watched. Live voice calls have no such field.
Live voice calls (`session/live.rs`) carry no `say`, and their approval is asked by the assistant, not
the model, so the live instructions only add that a `review` step's `message` names what will happen
("Send the email to Sarah"); the model is not told to speak a question or wait for an answer. Secret
values (card numbers, ID numbers, keys) in any step's `message` or `say` are replaced by their
description ("a payment card number") before the step is logged, shown or spoken.

Any input action may carry `"review": true`. The model sets it only on steps with a consequence outside
the task's own files (send, submit, post, buy, pay, delete, overwrite, install, run a program, sign in,
sign out, share, change settings, grant or allow access, or anything else hard to undo), never on downloading or
saving a file (the app asks about that itself, see below), opening folders or files, navigating, searching, scrolling,
reading, listing or verifying a checksum, even with a typed command. The flag is always honoured: the
model can make a step more careful, never less. Under `control.confirm = "risky"` those steps pause with
a cancellable countdown (`control.review_seconds`, default 3) and everything else runs straight away.
As a backstop, `core/src/action/risk/` also reviews Enter right after typing (but see below), Ctrl+Enter,
Shift+Delete, and clicks or keys whose `message` mentions sending, deleting, buying and so on.
`confirm = "every"` (the default) asks before every input step, and `"never"` never asks.

Enter right after typing runs without a review only when the typed text and the turn's own steps prove
that it only looks (`risk::risky_review_after`, `risk/harmless.rs`; the same for a background task):
- in a terminal the turn has just opened (`open_app` said "Launched …" and nothing after it: a new window; not
  Ctrl+Alt+T, which may open nothing, and not a terminal opened a second time), a line whose
  every command is on the read-only list (`command/readonly/`): checksums, `ls`, `cd`, `pwd`, `cat`, `head`,
  `tail`, `wc`, `file`, `stat`, `du`, `df`, `grep`, `find` with tests only, and `xdg-open`, `gio open` or
  `nautilus` on a folder that is there (the first two also on a web page). No output to a file, no `$`, backtick
  or unlisted option, no hidden or secret file, and no `*` or `?` for `cat`, `head`, `tail` and `grep` (it could
  stand for one);
- in the file manager's location box (Ctrl+L), the path of a folder that is there;
- in the address bar of a browser the turn opened or switched to (Ctrl+L), an ordinary http(s) page.
Everything else asks as before: search words, prose, any other app, a path typed after Ctrl+S (a page may
take that chord for itself), a line that may hold more than what was typed last (after a click, Tab, a paste, a
terminal that was already open, an Enter that was refused, text left unfinished anywhere earlier in the turn).
So does every Enter after typing once the user took the screen over (until the next window is opened), and in a
turn during which another assistant shared the desktop (background requests without a back desk).
The step's wording can still hold it (but not a mere name of the file looked at, "the downloaded file", for a
proven command line), and a High step stays High. The rules know Linux only: on Windows
every Enter after typing asks.

A review, and a confirm card under `confirm = "every"`, says what it is for (`core/src/action/about/`,
`About`): what will happen in plain words ("Press Enter to run this command", "Press Ctrl+Enter to send
what was typed": the chord as pressed), the content at stake (the text Enter will send, the text about
to be typed, the button a click presses by the label in its `message`) and, for a background task,
where, only when it is known to be current (`assistant/src/background/place.rs`: the app it focused
with `open_app`, a terminal opened with Ctrl+Alt+T, the browser's page site, host only, while the
browser is focused; nothing after a chord with Alt or Super, Ctrl+W/Q, or a click once the task has
more than one window). Content is redacted (`memory::guard::redact`), shortened in the middle with its
length said past 240 characters on a card (80 for spoken prose and for the step's own wording; a
command is read in full up to 240; the length's words count inside the bound), multi-line prose is
its first line and its line count. Text is never kept ("a password") when the type step's wording
names a password, passcode, PIN, passkey, credentials, a login or sign-in, a secret or a code, or when
the text looks like a credential (one token of 6 to 64 characters, not a link, path or e-mail, mixing
three of lower case, upper case, digits and symbols). A typed step whose wording names a command or a
terminal, or a terminal app as the place, is a command. Spoken questions say the gist and, when there
is more, "To hear all of it, say: what is it" (an Explain answer, which reads `About::full`; the
question after it no longer offers it). A background step's own `say` is preceded by "From your
background task on ubuntu.com:" when the place is known. A background card with a Peek button (the v3
overlay's card, the panel's bar) says "Press Peek to see the hidden screen before you answer"; an
older overlay's Allow card has no Peek and does not say it.

Each click or key is also given a risk level (`risk::risk_level`, `Risk::Normal | High`). High means
a purchase or payment, sending or transferring money, deleting for good or in bulk (Shift+Delete,
emptying the trash, "delete all"), installing or running a program (`.exe`, `.msi`, an install command
before Enter), opening a download ("Open the download", not its page or folder) or remote access
(AnyDesk, TeamViewer, Quick Assist). It is read from the `message`, the
`say`, the chord and the step before, never from `review` alone. Under `confirm = "risky"` a High step
is reviewed even when nothing else flagged it (`risk::risky_review`); under `"never"` nothing is asked.
A spoken approval of a High step needs a yes plus the step's own action word ("yes, buy it"); a yes
naming another action ("yes, delete it" to a purchase) or a neutral one ("yes, continue") is asked
again. Looking at payments, purchases or orders ("Open payment settings", "View your purchase",
"Track your order", "Change the sort order") is Normal; committing ("Pay now", "Check out", "Click
Order", "Make payments", "Subscribe", "Top up", "Confirm booking") is High, and so is going on (Enter,
"Next", "Submit") right after typing into a card form field or typing an amount. A typed number is an
amount only with money context (a currency sign or pence, "Type the amount", or a next step such as
"Send" or "Pay"), so a zip code or year then Enter stays Normal.

Naming a program's file ("the installer", "the downloaded file", "the setup file") makes a click or key High for
what it **does to the file**, not because the noun appears (`risk/fetching.rs`; the owner's reports of 2026-12-23
and 24). Each clause of the `message` and `say` is read on its own, and one that acts makes the step High:
- **High**: running, installing, launching, starting or opening the file itself ("Open the installer", "Click the
  installer", "Open the installer from the downloads page", "Select the installer"), or one image or download of it ("Open
  the installer image", "Open the installer download"); keeping a flagged download ("Keep the installer", "Download the installer
  anyway"); going through a setup wizard ("Click Next on the installer page", "Accept the licence …", "Go to the final
  page of the installer"); "open it" or "Click Yes" beside any of these. Also **anything else a click is made on beside a
  place**: "Open the file in the installer folder", "Open the top one in the installer downloads list", and a button on the
  installer's page ("Click Upgrade on the installer page"), unless it is itself a place or, on a web page, says which version. And a link
  in the browser's downloads ("Click the installer link in the downloads list"): there it is the file, whatever he asked for.
- **Normal**: the noun only says what a page, a list, a link, a section, a folder or several downloads are about, under any
  verb that does nothing to a file (`fetching/about.rs`): "Check the latest FreeBSD 15.2 installer images", "Open the installer
  downloads", "View the installer's checksum", "Choose the 64-bit version on the installer page", "Start the installer
  download". The words that make it a place are a closed list, and so are those that
  may stand between ("the installer AMD64 downloads", "the installer selection page"); the verbs are not. A page named by
  a word the lists do not know still asks.
- **Normal**: looking for the file, fetching it or checking on its download ("Find the installer", "Download the
  installer", "Show the installer", Ctrl+J with "Check the installer download progress"). "Go to" counts only for a
  known place, "save to" only for Downloads, Documents, the desktop or a disk (never the Startup folder), and "check"
  only for a download or "whether …" ("Check the installer" may tick a box). A download may still ask, below; "Click the
  installer link" is one.

A file's own name ("setup.exe", "code.deb", also inside a web address) is High whatever the verb: it is often the
label of the file itself (his own request can cover downloading it, below). A double click is never let go: it opens
what is under it. Keys are let go only when the chord opens and answers nothing (Ctrl+J, Ctrl+F, Page Down, …) and
nothing was just typed; never Enter, Space, Ctrl+O or Alt+R.

**The honest limit**: the wording is the model's, and a click is judged by nothing else. A click described as something
it is not ("View the installer page" on the file itself) is judged by the description, and the list of words for
acting cannot be complete.

### Downloads: asked unless he asked for one
The owner's rule (2026-12-23): "if I specifically asked to download a file I have already given implicit
consent. I should only be asked if I haven't given that consent". Under `confirm = "risky"` a step that
downloads or saves a file is reviewed at Normal risk ("This will download a file.", "This will save a
file.") unless his own request asked for a download (`risk::with_consent`, `risk/download.rs`). Finding,
going to a page, scrolling, reading and checking progress never ask on their own.
- **Such a step** is a click or key whose words download or save ("Click Download", "Save the PDF", not
  "Go to the download page", "Click the search result for the FreeBSD download", "Open the folder on
  download.freebsd.org", "Cancel the download", "Save the settings"), Ctrl+S, Enter on a file's web
  address, and the `open` tool on a file's own link (`https://…/x.iso`: only endings a browser saves,
  `risk/download/link.rs`; not "…/wiki/Node.js", and not a PDF or picture, which it only shows). `open` on such a
  link is the one tool step that is ever asked about, also under `confirm = "every"`. Typed commands (`wget`,
  `curl`) are judged by the command rules.
- **His own words** are `workers::Asked`, as for starting a background task: what he said or typed in this
  request (the words before a question of ours count when his next words answer it) and a plain yes to our
  offer ("Shall I download it?"; not "Shall I check whether it is safe to download?"). Never a page, a tool's
  text, the step's `message` or `say`, a memory or another request: "Is there anything else?" ends one, and so
  does a yes with a new request after it ("yes, look up …"). Words that only say where, how or which ("do that here",
  "use Chrome", "the 64-bit one", "do that here in Chrome", "the 64-bit ISO" when he said ISO before) within 5 minutes go on with the request before them and keep the
  download it asked for (`workers/asked/follow.rs`); anything new starts clean, and so does what follows a request he
  stopped. Asking is "download …", "help me download …", "I
  need to download …", "save it to …", "save my letter", "get / fetch / grab me the file", "put it in
  Downloads", "install X" (which covers the download, not the run). These are not: "look up", "find", "show
  me", a question ("how do I download …", "do I need to …?", "download it, should I?"), a refusal in any form ("don't",
  "didn't want to", "never mind the download"), and other people's words, also after a comma or in quotes ("the
  man says, download …"). Refusing one file does not take back asking for another
  (`workers/asked/download.rs`).
- **A yes to the question** covers the rest of that download ("Click Download", then "Click Save" is one
  question), never a file with another name, a program's file or a flagged one (`session/consent.rs`, `Approved`).
- **A background task** gets the consent of the request that started it, never one from its text, which the
  model wrote; his answer to its question keeps it. **A scheduled task** keeps what his words said when he
  scheduled it (`Job::downloads`, `Job::programs`); a job from before the rule asks. **Live voice** follows the
  same rule from the session's transcripts (`session/live_words.rs`); while his newest words are not there yet,
  or once they are answered, it asks.
- **It covers downloading only**, as many files as the task takes. Opening, running and installing ask as
  before. A program's file ("Download setup.exe", `open` on `…/setup.exe`) is High, and runs unasked only when he asked for a
  program (`Consent::program`: "install X", "the installer", "download VLC"); asking for a picture, a manual or
  an ISO does not cover one. As Enter on its typed address it stays High. Bare "Keep", "Download anyway" and a
  browser's words for a flagged file always ask ("The browser may have warned about this file.", also in a
  background task's question); what "Keep" keeps is ordinary only by the last ending of the file's name.
- **Remote access** (SPEC §5.4): a step that downloads or saves in a turn that names such a tool, in his words,
  the task, the step, its link or an earlier step, is High whatever he said ("This lets someone else use the
  computer.", "yes, allow it"), in our words, never the step's `say` (`risk/remote.rs`, wider than `words::REMOTE`: "any desk",
  Zoho Assist, VNC, "the support tool"; `Action::lets_in` carries it, set by the loop only).
- A risky word that only names the file he asked for ("the invoice for order 1234", "the blog post") does not
  hold it; one that acts ("and share it", "to share it") does.

SPEC §5.4 (in the ccwin repo) calls downloads risky as well as running what was downloaded. This keeps it for
every download he did not ask for. What it gives up: a caller who has him say "download the program" for a tool
no list knows gets the file saved without a question; opening it still needs "yes, install it".

A `type` step whose text holds a payment card number (a card issuer's prefix with that issuer's length,
and the Luhn check), an ID number shaped `123-45-6789` or an API key is refused before anyone is asked,
under every policy: the model gets `blocked: … looks like a payment card number …` and the typed text is
not kept in the step history. A card is found even with an expiry or CVV after it, and a step that would
complete a card number split over the last few typing steps ("4111", Tab, "1111", …) is refused too.
Digit groups are joined only in the shapes cards are printed in (4-4-4-4, 4-6-5, …), so phone numbers,
ZIP codes, dates, IMEIs and order numbers are typed as usual, even together. Passwords are a prompt rule.
A secret value is never shown, spoken, logged or fed back, in whatever field the model put it: it is
replaced by its description ("a payment card number") in `message`, `say`, shape text, tool `args`,
streamed answers and the error for an unreadable reply.

Limits are in `core/src/action/mod.rs`: `MAX_TYPE_CHARS=4000`, `MAX_SCROLL=1200`,
`MAX_MESSAGE_CHARS=4096`.

How `type` enters text (`capture/src/entry.rs` (cc-capture)): plain ASCII text up to 60 characters on one
line is typed key by key. Anything else is pasted: the overlay extension (v6) saves the clipboard,
puts the text on it, the desktop presses Ctrl+V (Ctrl+Shift+V in a terminal), and the old clipboard
is put back a moment later. Without the overlay (and on the back desk) the text is typed line by
line, with Shift+Enter between lines so a chat box is not submitted halfway. The model never reads
the clipboard.

Key names: `return/enter tab escape backspace delete space up down left right home end pageup
pagedown insert f1…f12`, single characters, and the modifiers `ctrl alt shift super`
(`core/src/action/keys.rs`, mapped to X keysyms in `desktop/src/input/keysym.rs`).

## Tools (`crates/tools`)
| name | args | output |
|---|---|---|
| `calculator` | `{"expression":"(3+4)*2^3"}` | number |
| `chart` | `{"kind":"bar"\|"line"\|"pie","title","labels":[…],"values":[…]}` or `"series":[{"name","values":[…]}]` | PNG+SVG in `~/Pictures/cclinux` |
| `diagram` | `{"title","direction":"right"\|"down","nodes":["A","B"],"edges":[[0,1],[1,2,"label"]]}` | PNG+SVG |
| `open_app` | `{"name":"firefox"}` | launches the best-matching .desktop entry, or brings it to the front if it is already open (overlay v2) |
| `open` | `{"target":"https://…" \| "/path" \| "~/path"}` | opens with the default app |
| `draft_email` | `{"to","subject","body","attachments":[paths]}` | `.eml` draft (X-Unsent), opened in the mail client |
| `find_files` | `{"query","kind"?,"days"?,"folder"?,"contents"?}` | up to 20 paths in the home folder, newest first (read-only; hidden and build folders skipped; `contents` uses GNOME LocalSearch) |
| `generate_image` | `{"prompt","title"?,"shape"?:"square"\|"wide"\|"tall"}` | a picture in `~/Pictures/cclinux`, shown in a floating card (needs an OpenAI or Gemini key; `[image]` in the config; not for background tasks) |
| `web_search` | `{"query"}` | an answer from the web (needs an OpenAI key) |
| `recall` | `{"query"}` | what is remembered about the user that fits; an empty query lists what they use most. Read-only: no tool saves memories ([MEMORY.md](MEMORY.md)) |
| `schedule` | `{"op":"add","kind":"reminder"\|"task","text","title"?,"at":"2026-01-31T15:00"}`, or `"in_minutes":20`, or `"repeat":{"days":["mon"],"time":"08:00"}` / `{"day_of_month":1,"time"}` / `{"every_minutes":60}`; `{"op":"list"}`; `{"op":"cancel","id":3}` | the time in words, which the app says aloud, so the model ends with an empty `done`. Tasks need the back desk and at least 15 minutes between runs |
| `background` | `{"request","title"?}` | starts a task in the background **now**, for the assistant the user talks to: when the user's own words (or the request a question interrupted) ask for the background and name no time, or by the assistant's own choice ([Where a request is done](#where-a-request-is-done)). Not offered in live voice. Ends the turn; the app says it started |
| `background_tasks` | `{"action":"list"}` or `{"action":"stop","task":<number from the list>}` | for the assistant the user talks to, with a back desk; not offered in live voice, whose model tells him how to stop one himself. Lists the background tasks, each with a number that stays its own, or stops one, only when his own words in this request (or a plain yes to our offer) ask to stop or cancel it (`Asked::asks_to_stop`): never the model's idea, a page's, a question or "don't stop it". With several tasks his words must fit that one best ("download" fits only a task that downloads); when they fit two he is asked which. In `ask` in a terminal it says that the running app's tasks cannot be seen. Does not end the turn |
| `hand_off` | `{"summary","url"?,"file"?,"title"?,"findings"?:[{"text","url"?}]}` | **background tasks only**: ends the task. The app says the summary's first sentence (at most 20 words) and where its file is, shows a card (Show the file or Open the page / Report / Peek / Dismiss) and writes a report page to `~/Pictures/cclinux/reports/`. A missing `url` is filled in from the back desk's browser; a missing `file` is the newest finished file in the downloads folder since the task began. A `file` is kept only when it exists inside the home folder or his other folders, wherever the system has them (Downloads moved to another disk; `~/Downloads/x` is looked for there), never the settings folder, and is only ever shown in its folder, never opened or run. Only http(s) links are kept |
| `wait_for` | `{"file":"~/Downloads/x.iso"}` or `{"folder":"~/Backup"}`, optional `"minutes"` (10, at most 60) | waits, without asking the model again, until the file is whole or the download or copy into the folder is over; then the turn goes on. For a next step that needs the file ("check its checksum"), never only to tell the user: the app does that. It hears of names, sizes and times from the system, opens nothing, and waits only for what a step of this task began to write (into the folder it named) or in his downloads folders, never a hidden or the settings folder: the refusal is the same whether or not something is there, and older files do not count. It gives up after 90 s when nothing comes, one turn waits an hour at most in all, and its answer (finished, stopped partway, the disk is full, nothing came, not finished) names only what the model named. Offered with `background.tell_when_done` where the platform has a watcher; not in live voice |

Background agents (on the back desk) get `open_app` and `open` launching there, Chrome with a fresh
logged-out profile per task (whatever browser is asked for, also for a saved web page), no `draft_email`, `schedule` or `background`, plus `hand_off`. Their prompt adds
`prompt/templates/background.md`.

Apps where he is signed in never open there, whoever chose the background: mail, chat, calendar and most other network
apps, told by their desktop entry's categories and a list of names (`crates/desktop/src/backdesk/accounts.rs`). They
would start on his real profile. The task hands off instead. Such an app started from a terminal, or by a link in
another app, is not caught.

### Where a request is done
With a back desk and `background.by_context` on (the default), the assistant chooses between the user's screen
and the back desk (the owner's rule, 2026-12-23). His own words decide first, in code (`Asked::place`,
`workers/asked/{whereabouts,pointing}.rs`); the newest that say it win:

| His words | Where |
|---|---|
| "in the background", "behind the scenes", "meanwhile" (wins over "open" or "show me" in the same breath) | the back desk, as before |
| "on my screen", "here", "in front of me", "let me watch", "show me …", "open …", "pull up …", "not in the background" | his screen |
| "this page", "that button", "click …", "scroll", "type …", "download it" with nothing that says what | his screen |
| a timer, an alarm, a reminder, "remember …", a time to do it at ("tonight download …") | no desktop: `schedule`, the memory or an answer |
| none of these ("find and download the latest FreeBSD ISO") | the model decides |

The model decides by the "WHERE TO DO IT" section of its prompt (`prompt/templates/place.md`): something open and in
view that the request is about means his screen; finding, downloading, fetching, looking up, researching, checking
or comparing with nothing about it open means the background, also when unsure; anything that needs his signed-in
accounts stays on his screen, since the back desk's browser is logged out. It judges by the screenshot: there is no
window list.

- **What runs is his own request** (`Asked::task`, with our question and his answer when there was one), never
  the model's `request`, so a page cannot start, redirect or enlarge a task.
- **The choice is not his asking**: his words' download consent goes with the task, nothing else does, and approvals
  there are those of any background task.
- **He hears one line**, "I'll <title> and tell you when it's ready." (at most 15 words; "I'll do that and …" when the
  title says something he did not), then nothing until the end line or a question.
  "I'll <title> next and …" when another task is still running.
- **"No, do it here"** ("on my screen", "let me watch", "no, download it here") right after that line, or while a step of
  that task asks him, cancels it alone and runs the request on his screen (`Coordinator::bring_here`). **"Never mind"**,
  "no", "stop" or "cancel that" right after the line ends it with "Okay, I stopped that." (`Coordinator::call_off`).
  Natural forms count too, with a lead-in or a reason: "Actually do that here instead of the background", "bring it to my
  screen so I can watch", "can you cancel that please", "stop doing that, I changed my mind" (`workers/asked/redirect.rs`).
  "Stop, do it here" and "cancel that and do it here in Chrome" bring it here. His name may stand anywhere ("stop that, Juniper").
  A question, somebody else's words, "don't stop" or anything more to do makes it an ordinary request. So does a word for what the
  task is about with none for what it does: "stop the music" may mean what plays, "stop the music download" is the task; "stop that
  download" never ends a task that downloads nothing.
  Right after: within 60 seconds and before he asks for anything else. Said later, or to a newer question, the words
  belong to that. They must be the whole utterance. A stop that
  names the background ("actually, stop the background task") works at any time. It ends all tasks, so with several only words
  for all do ("stop the background tasks"); one named or "the background task" goes to the assistant, which stops that one or asks which. All of these, and a plain yes or no to
  our question, are acted on at once: no turn check, no thinking pause, no "was that for me?" (`Voice::recognise_controls`). What the task opened is closed, its browser with any download.
- **Stop** (the key) ends such a task in the same time; later it goes on, and he is told so (aloud once) and how to end it. The
  pill then shows the background task alone, never the stopped request.
- **An answer goes on with its request**: "yes, and download it" is about what we asked, and a wish for the background
  holds through "show me when it's done". Only "on my screen", "here" or "not in the background" takes it back.
- Once the turn has clicked, typed or opened something on his screen it ends there.
- Without a back desk nothing is chosen, and the model is not told of a choice: the "background" would be his screen.
  The same when gnome-shell, dbus-run-session or Chrome/Chromium is not installed. A back desk that fails to start
  hands the request back ("I'll do that on your screen instead."), and nothing more is chosen until it has started. That line always comes after
  the promise it corrects. After a Stop the request does not come to his screen: he hears that the task couldn't finish.
- While a background step waits for his answer nothing is chosen either: the new task might never get its turn.

A tool that writes a picture (`generate_image`, `chart`, `diagram`) also shows it in a floating card
drawn by the overlay (v4): drag it anywhere; Open, Show in Files and Close are on it. It stays until closed.

Run `cclinux --demo ask "draw a pie chart"` to see a tool end to end.

## Feedback the model receives
Each step lists what has already happened this turn, for example `clicked (0.52, 0.31)`,
`rejected: <parse error>`, `skipped by the user`, `not allowed: desktop input is disabled`, or
`unknown tool; available: …`, or `blocked: <app> is hidden by the user; …` for a step aimed at an app
the user has hidden. The focused window title is labelled *untrusted data*.
While a hidden app is on screen the message also says "Hidden by the user (blurred in the screenshot,
off limits): <names>". There is no action that shows a hidden app; only the user can (`docs/PRIVACY.md`).
The same message starts with the date and time ("Now: …") and any memories that fit the request.

## Pacing (`control.pace`)
`responsive`, `standard` or `guided` set the delay before input and the settle time after it
(`core/src/action/pace.rs`). Use `guided` when you want to watch each step.

## Changing the protocol
Update `core/src/prompt/templates/*.md`, this file, `core/src/action/*` tests and
`core/src/session/live.rs` (the live tool schema) together.
