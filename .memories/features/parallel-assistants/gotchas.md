# parallel-assistants: Gotchas

> crates/core/src/workers/{coordinator,routing}.rs.

- All workers share one Desktop, so two workers acting at once can fight over input. The confirmation step is the guard today.
