# two-daemons-socket: Completed

> Single instance: app/src/instance.rs, app/src/ipc.rs, app/src/cli.rs, app/src/daemon.rs.

- 2026-12-21: lock + own-socket removal + `cclinux quit`. Regression tests: `instance::tests::a_second_lock_is_refused_while_the_first_is_held`, `instance::tests::an_exiting_copy_leaves_another_copys_socket_alone`.
