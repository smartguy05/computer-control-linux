# config-secrets: Gotchas

> crates/core/src/config/*, crates/app/src/secrets.rs.

- The keyring crate needs a Secret Service (gnome-keyring). Headless sessions have none, so use env vars there.
- Never log a key. http.rs redacts `key=` in error text.
