# .memories

Durable working notes for humans and AI agents. Read the folder for the area you're changing before you
start, and update it while you work.

```
.memories/
├── features/<feature>/   one folder per feature area
└── bugs/<bug-slug>/      one folder per bug (open or fixed)
    ├── todos.md          open work: "- [ ] …"
    ├── notes.md          how it works, decisions, file pointers
    ├── gotchas.md        surprises, traps, things that are unverified
    ├── completed.md      "- YYYY-MM-DD: what was done" (moved from todos)
    └── plans.md          future ideas not yet committed to
```

Feature folders: providers, voice-pipeline, voice-live, screen-understanding, computer-control,
wayland-portals, ui-panel, tray-hotkey, tools-charts, tools-diagrams, app-control,
parallel-assistants, background-tasks, config-secrets, packaging, overlay, memory, scheduling,
annotations, image-gen, privacy, portability, audio-windows, spoken-approvals, problem-reports,
eyes-free, speed, settings-window.

## Rules
- When you finish a todo, move it to `completed.md` with the date.
- Mark anything not tested on a real Ubuntu desktop as **unverified** in `gotchas.md`.
- For a new bug, create `bugs/<short-slug>/` with all five files. Record the root cause in `notes.md`,
  the fix and its regression test in `completed.md`, and anything still open in `todos.md`.
- Keep entries short and specific: file paths, function names, commands.
- Never write secrets, keys or personal data here.

## Template (each file)
```markdown
# <name>: <Todos|Notes|Gotchas|Completed|Plans>

> <one-line scope: which files/crates>

- item
```
