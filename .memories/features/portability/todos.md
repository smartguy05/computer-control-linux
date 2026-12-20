# portability: Todos

> Shared crates on Windows.

- [ ] Add `cc-providers` to the `windows` CI job once it is shown to build with MSVC (aws-lc-sys).
- [ ] Add `cc-tools` after it no longer depends on `cc-desktop` (phase C3).
- [ ] `cclinux`-named strings still in `crates/app` (clap name, keyring service) belong to the Linux binary; leave them.
- [ ] Windows terminal ids for `cc_capture::entry::is_terminal` (or a per-platform list) with the Windows desktop crate.
