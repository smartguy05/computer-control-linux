# demo-lowercase-paths: Notes

> Demo provider (crates/providers/src/demo/mod.rs) printed file paths in lowercase.

- Root cause: the reply was built from the lowercased request used for keyword matching.
