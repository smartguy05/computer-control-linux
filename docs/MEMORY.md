# Memory and schedule

Not to be confused with `.memories/`, the working notes for people developing cclinux.

## Files (`~/.local/share/cclinux/memory/`, readable only by you)
| File | Holds |
|---|---|
| `memory.toml` | preferences, facts, routines and how-tos. Edit it freely; only `text` is required |
| `usage.json` | how often and how recently files, apps and sites (host only) were opened |
| `schedule.json` | reminders and scheduled tasks |
| `vectors.bin` | embeddings of memories and of the files, apps and sites used most, rebuilt when missing |

`core/src/store_file.rs` handles all three data files: lock, re-read, change, replace in one step. A file that
does not parse is left alone and the last good copy stays in use.

```toml
[[memory]]
kind = "routine"            # preference | fact | routine | howto (default fact)
name = "start my workday"   # routines and how-tos only
text = "Open Slack and the calendar"
```

## Learning (`assistant/src/memory/`)
Off until `learn = true`. Runs for voice, typed and live requests and for `cclinux ask`, but not for scheduled tasks.

The main model has **no tool to save memories**, because it reads the screen and web pages, and a page could
talk it into one ([ADR 5](adr/0005-memory-from-user-words.md)). After each turn:
1. `cue.rs` decides locally whether you said something worth keeping: a fixed phrase ("remember that", "when I
   say"), or closer in meaning to statements about oneself than to requests. Most turns stop here.
2. `learn.rs` sends your words, your last three sentences, what was opened for you (file, app or host) and
   related memories to the model, which answers what to save, replace or forget. It can only change memories it was shown.
3. `guard.rs` refuses passwords, keys and card numbers. The app says what happened.

`howto.rs` notes how tasks of four or more steps on your screen were done, from the list of steps (typed text
removed). Prompts present these as hints that may be out of date.

## Use in prompts (`core/src/memory/context.rs`)
The prompt is sent again on every step, so it is kept small:
- **Core** (`core_chars`): preferences, then facts, newest first, then routine names. At the end of the system
  prompt, and the same until memory changes, so providers can cache it.
- **Matches** (`match_chars`): memories, files, apps and sites that fit the request, in the user message with the
  time. Found by `select.rs`: cosine similarity plus a bonus for shared words.
- **`recall`**: the model can look up the rest.

Embeddings come from bge-small-en-v1.5 on the CPU (`crates/embed`): about 5 ms a request and 80 MB of memory.
There is no vector database: comparing with a few thousand vectors takes no noticeable time. Without the model
files, only words are compared (`cclinux doctor` says so). Measure search and the learning check with:

```bash
cargo test --release -p cc-embed -- --ignored --nocapture
```

Run with `CCLINUX_LOG=info` (the default) to see the tokens of each call and how many were cached.

## Schedule (`core/src/schedule/`, `assistant/src/schedule/`)
- The `schedule` tool adds, lists and cancels. Background agents do not have it. The app reads the time back.
- `runner.rs` checks the wall clock every 5 s, so suspends, clock changes and CLI edits are noticed.
- Tasks are crossed off before they start (never run twice), reminders after they are delivered (never lost).
- "Every morning …, in the background" goes to the primary assistant, which can schedule (`workers/routing.rs`).
- Reminders are spoken and shown on a card (a notification without overlay v3). "Snooze 20 minutes" and "done" are
  understood locally for 5 minutes (`phrases.rs`).
- More than `missed_after_minutes` late counts as missed: reminders are read out together, tasks offered on a card.
- Scheduled tasks use worker ids from `SCHEDULED_BASE` on the background queue.
- Times of day are local and survive daylight saving changes; the 31st becomes the last day of shorter months.
