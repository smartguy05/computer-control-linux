# parallel-assistants: Notes

> crates/core/src/workers/{coordinator,routing}.rs.

- At most 3 workers (MAX_WORKERS). The primary keeps the conversation history, and extras are short-lived.
- Routing prefixes: meanwhile, in parallel, at the same time, simultaneously (case-insensitive).
- A generation counter drops queued requests after cancel_all.
- 2026-12-16: see ../background-tasks/ — "meanwhile …" now goes to the back desk when it is available.
- 2026-12-17: requests for later ("every …", "in N minutes", "remind me") are never routed to the background: only the primary has the `schedule` tool.
