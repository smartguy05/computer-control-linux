# Problem reports (for the helper)

The assistant's user may not be able to describe a bug or use GitHub. With problem reports on, the
assistant notices when things keep going wrong, offers aloud to tell you ("That's gone wrong a few
times. Should I let Anthony know so he can fix it?"), and only on a clear spoken **yes** files an
issue in your **private** GitHub repository. The user can also ask at any time: "report a problem",
"send a bug report", "tell Anthony it's broken", "something is wrong, tell my grandson".

Reports are **off by default**. Nothing is ever sent without the user's yes (or your own
`cclinux report` command). What a report contains is listed in [PRIVACY.md](PRIVACY.md#problem-reports).

## Setup

1. **Create a private repository** for the reports, e.g. `you/grandpa-reports`. It only holds issues.
2. **Optional, for screenshots**: a second private repository, e.g. `you/grandpa-report-files`. The
   issues API cannot take pictures, so a picture is committed there (`reports/<date>/<id>.jpg`) and
   linked from the issue. Leave `files_repo` empty and no picture is ever offered.
3. **Create a fine-grained personal access token** (GitHub › Settings › Developer settings ›
   Fine-grained tokens):
   - *Repository access*: only the report repository (and the files repository, if any).
   - *Permissions*: **Issues: Read and write** on the report repository; **Contents: Read and
     write** on the files repository only. Nothing else (no code, no administration). Creating labels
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
   max_per_day = 3                           # most offered or sent in a day (queued count too)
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
- Never for one ordinary failure, a request the user stopped, or while another question, a reminder
  or the stronger-model retry offer is waiting. The retry is always offered first.
- After a "no": quiet for six hours. At most `max_per_day` offers and reports in 24 hours.

## When it cannot send

Offline, a GitHub error (5xx) or a rate limit: the report waits (redacted, in
`~/.local/share/cclinux/reports/`, private files) and is tried again at start-up and every 15 minutes,
oldest first, at most 5 times. The user hears "I couldn't reach the internet, so I'll send it later."
