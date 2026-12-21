# two-daemons-socket: Gotchas

> Single instance: app/src/instance.rs, app/src/ipc.rs, app/src/cli.rs, app/src/daemon.rs.

- A second start waits up to 5 s for the running copy's socket (it may still be starting) before sending `show`.
- **Unverified** on a real login: autostart plus a launcher click should now leave one `cclinux` process.
