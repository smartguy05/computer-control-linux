# two-daemons-socket: Notes

> Single instance: app/src/instance.rs, app/src/ipc.rs, app/src/cli.rs, app/src/daemon.rs.

- Symptom (2026-12-21): two daemons ran for 2.5 days, an autostart copy of an old build and a `systemd-run` copy; the pill, mic and tray misbehaved.
- Root cause: every exiting daemon removed `$XDG_RUNTIME_DIR/cclinux.sock` unconditionally (`daemon.rs`), even one another copy had bound; the next `cclinux run` saw no socket and started a second copy.
- Fix: `instance::lock` holds `cclinux.lock` (std `File::try_lock`) for the daemon's life, passed into `daemon::run`; `ipc::serve` returns an `OwnSocket` that removes the socket only if its (dev, inode) is unchanged. A socket that answers while we hold the lock is an old, lockless build: refuse to start.
