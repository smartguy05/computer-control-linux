# config-secrets: Notes

> crates/core/src/config/*, crates/app/src/secrets.rs.

- Config is TOML at ~/.config/cclinux/config.toml, and every key is optional (serde defaults). The example is in packaging/config.example.toml and is tested to parse.
- Keys: env var first (ANTHROPIC_API_KEY/OPENAI_API_KEY/GEMINI_API_KEY), then the keyring service `cclinux`. `key set` reads stdin.
- 2026-12-17: `[image] provider = auto|openai|gemini|off`, `model` (`core/src/config/image.rs`, `ImageConfig::pick`). Auto reads both keys at startup.
- 2026-12-20: data files now live in `config::data_dir()` = ProjectDirs local data dir (same on Linux). Folder names come from `cc_core::app::name()`; see features/portability.
