# Problem reports (for the helper)

The assistant's user may not be able to describe a bug or use GitHub. With problem reports on, the
assistant notices when things keep going wrong, offers aloud to tell you ("That's gone wrong a few
times. Should I let Anthony know so it can be fixed?"), and only on a clear spoken **yes** files an
issue in your **private** GitHub repository. The user can also ask at any time: "report a problem",
"send a bug report", "report this", "tell Anthony it's broken", "tell Anthony about this",
"something is wrong, tell my grandson", "it's gone wrong again, can you tell Anthony". Only those
shapes, said on their own, count: "tell Anthony I'll be late" or "report on the news" are ordinary
requests.

Reports are **off by default**. Nothing is ever sent without the user's yes (or your own
`cclinux report` command). What a report contains is listed in [PRIVACY.md](PRIVACY.md#problem-reports).

## Setup

1. **Create a private repository** for the reports, e.g. `you/grandpa-reports`. It only holds issues.
   It must be private: before its first request the assistant asks GitHub whether each repository is
   private, and sends nothing to one that is not (a typo in `repo`, or a classic token that can reach
   a public repository, then fails safe with a "not set up" notice instead of publishing his words).
2. **Optional, for screenshots**: a second private repository, e.g. `you/grandpa-report-files`. The
   issues API cannot take pictures, so a picture is committed there (`reports/<date>/<id>.jpg`) and
   the issue links to its page in that repository (a plain link with the path; it opens for whoever
   can see the private repository, never through an address carrying a token). Leave `files_repo`
   empty and no picture is ever offered. The picture blurs every app marked as hidden, even one
   the user allowed for a while.
3. **Create a fine-grained personal access token** (GitHub › Settings › Developer settings ›
   Fine-grained tokens):
   - *Repository access*: only the report repository (and the files repository, if any).
   - *Permissions*: **Issues: Read and write** on the report repository; **Contents: Read and
     write** on the files repository only. Nothing else (no code, no administration). *Metadata:
     Read* comes with every fine-grained token; it is what the privacy check reads. Creating labels
     is part of Issues; if GitHub refuses it, issues are filed without labels (the title still
     carries the name).
   - Why two repositories: the token on the user's computer can then write only issues of one
     repository and files of a throwaway one, never anybody's code.
4. **Store the token on the user's computer** (never in the config file):
   ```bash
   cclinux key set github          # paste the token; kept in the GNOME keyring
   # or: export CCLINUX_GITHUB_TOKEN=…   (ccwin: CCWIN_GITHUB_TOKEN, `ccwin key set github`)
   ```
5. **Turn reports on** in `~/.config/cclinux/config.toml`:
   ```toml
   [report]
   enabled = true
   repo = "you/grandpa-reports"
   files_repo = "you/grandpa-report-files"   # or "" for no pictures
   reporter = "Grandpa"                      # title prefix and label
   reporter_email = ""                       # optional, put in the body
   helper_name = "Anthony"                   # "Should I let Anthony know?"; empty: "your helper"
   max_per_day = 3                           # most offered or sent in a day (queued today count too)
   ```
6. **Check it**: `cclinux report --dry-run "testing the setup"` prints the report as it would be sent
   (nothing is sent, the token is not read). `cclinux report "testing the setup"` files a real one.

With `enabled = true` but no repository or token, a notice says what is missing at start-up, and a
spoken "report a problem" gets "I can't send problem reports yet: they aren't set up on this
computer." If GitHub later refuses the token or repository (401, 403, 404), the user hears that
once and you get a notice; such reports are not retried.

## Finding and fixing reports

Every issue carries the labels `reporter: <name>`, `auto-report` and `v<version>`, and its title is
`[<name>] <reason>: <first words of what was asked>`. Filter with
`is:issue is:open label:"reporter: Grandpa"` or `label:auto-report`. The same trouble within 7 days is
added as a comment on the open issue instead of a new one (matched by the labels and the
`[<name>] <reason>:` title prefix), so close an issue once it is fixed.

## When the assistant offers

- Two failures of the same kind, or three of any kind, within ten minutes; the stronger-model retry
  failing too; a crash on the last run; "that didn't work" (or similar) right after a failure; the
  same request three times in five minutes; three "I didn't catch that" in a row.
- Never for one ordinary failure, a request the user stopped, while a request is running, or while
  another question (a spoken approval, a background step waiting for its yes, a fresh hand-off), a
  reminder or the stronger-model retry offer is waiting. The retry is always offered first. Never
  when reporting is not set up, and not again that session once GitHub refused the token.
- A complaint is taken as one only when it is all that was said ("that didn't work", "it's stuck",
  "nothing happened"); "my printer isn't working, can you help?" is an ordinary request, and an
  offer it makes due waits for its end. Some complaints count only on their own: "nothing happened
  in the news today" is no complaint. A bare word is never one ("Frozen.", the film; "stuck"; "no,
  not right now"): "it froze", "it's stuck", "the computer crashed" are.
- After a "no" (or Stop): quiet for six hours. At most `max_per_day` offers and reports in 24 hours
  (reports sent, and reports queued, in that day). Both are kept across restarts (in the outbox's
  file).
- The offer is said and shown; if it cannot be played or heard it becomes a card. The Stop key, or a
  spoken "stop", ends it at once with nothing sent, also at the picture question (that counts as a
  no), and so does a no to sending at all there ("no, don't send anything", "don't tell him", "send
  nothing"); "no" to the picture ("no", "no, don't send a picture") sends the note alone.

## When it cannot send

Offline, a GitHub error (5xx) or a rate limit (429, or a 403 that says so or gives `retry-after`):
the report waits (redacted, in
`~/.local/share/cclinux/reports/`, private files) and is tried again at start-up, then 15 minutes
after it was queued, then hourly, then every 6 hours once it has waited a day, oldest first. The user
hears "I couldn't reach the internet, so I'll send it later." A report that still has not gone after
**7 days** is given up (after one more try past the week, so a clock jumping ahead never drops it at
once): you get a notice on screen and a warning in the log. Times ahead of the clock (it was put
back) count as now, so a wrong clock never fills the day's limit or stops retries. If he asks for a
report while only unsent reports fill the day's limit, he hears that notes are waiting to be sent,
never that you were told; when nothing was sent or waits (`max_per_day = 0`), only that there is no
room today.
