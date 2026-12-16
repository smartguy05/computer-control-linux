# packaging: Notes

> packaging/*, scripts/*, .github/workflows/ci.yml.

- install.sh: apt deps, rustup if missing, cargo build --release, ~/.local/bin/cclinux, .desktop file, --autostart, --no-voice, whisper.cpp from source, `pipx install piper-tts`, models.
- CI: ubuntu-24.04 with libgtk-4-dev libasound2-dev libdbus-1-dev, running fmt, clippy -D warnings and tests.
- scripts/dev-check.sh is what CI runs.
