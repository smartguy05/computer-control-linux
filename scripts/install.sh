#!/usr/bin/env bash
# Install computer-control-linux on Ubuntu (GNOME, Wayland).
#   scripts/install.sh              build + install cclinux, whisper.cpp, piper, speech and memory models
#   scripts/install.sh --autostart  also start hidden at login
#   scripts/install.sh --no-voice   skip whisper.cpp / piper / all models (memory then matches exact words only)
set -euo pipefail
cd "$(dirname "$0")/.."
AUTOSTART=0; VOICE=1
for a in "$@"; do
  case "$a" in
    --autostart) AUTOSTART=1 ;;
    --no-voice) VOICE=0 ;;
    *) echo "unknown option $a"; exit 2 ;;
  esac
done
BIN="$HOME/.local/bin"; APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$BIN" "$APPS"

echo "== system packages (sudo)"
sudo apt-get update
sudo apt-get install -y build-essential pkg-config cmake git curl \
  libgtk-4-dev libasound2-dev libdbus-1-dev libpipewire-0.3-dev libclang-dev \
  xdg-desktop-portal xdg-desktop-portal-gnome libglib2.0-bin \
  gnome-shell-extension-appindicator espeak-ng pipx

echo "== rust"
if ! command -v cargo >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi

echo "== cclinux"
cargo build --release -p cclinux
install -m 755 target/release/cclinux "$BIN/cclinux"
install -m 644 packaging/dev.cclinux.Assistant.desktop "$APPS/dev.cclinux.Assistant.desktop"
if [ "$AUTOSTART" = 1 ]; then
  mkdir -p "$HOME/.config/autostart"
  install -m 644 packaging/dev.cclinux.Assistant-autostart.desktop "$HOME/.config/autostart/dev.cclinux.Assistant.desktop"
fi
CONF="${XDG_CONFIG_HOME:-$HOME/.config}/cclinux/config.toml"
if [ ! -f "$CONF" ]; then
  mkdir -p "$(dirname "$CONF")"
  cp packaging/config.example.toml "$CONF"
  echo "wrote $CONF"
fi

if [ "$VOICE" = 1 ]; then
  echo "== whisper.cpp (speech to text)"
  if ! command -v whisper-cli >/dev/null; then
    SRC="${XDG_CACHE_HOME:-$HOME/.cache}/cclinux/whisper.cpp"
    [ -d "$SRC" ] || git clone --depth 1 https://github.com/ggml-org/whisper.cpp "$SRC"
    cmake -S "$SRC" -B "$SRC/build" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF -DWHISPER_BUILD_TESTS=OFF
    cmake --build "$SRC/build" -j --config Release --target whisper-cli
    install -m 755 "$SRC/build/bin/whisper-cli" "$BIN/whisper-cli"
  fi
  echo "== piper (text to speech)"
  command -v piper >/dev/null || pipx install piper-tts
  scripts/download-models.sh
fi

gnome-extensions enable ubuntu-appindicators@ubuntu.com 2>/dev/null || true
echo "== overlay (GNOME Shell extension)"
scripts/install-extension.sh
case ":$PATH:" in *":$BIN:"*) ;; *) echo "NOTE: add $BIN to your PATH" ;; esac
cat <<MSG

Installed. Next:
  cclinux key set anthropic      # or openai / gemini
  cclinux doctor --screenshot --input
  cclinux                        # or open "Computer Control" from the app grid
  cclinux wakeword setup         # hands-free: record your wake phrase
Edit $CONF to enable screen context, actions, the wake word and memory (learn = true).
Log out and back in once so GNOME loads the overlay extension.
MSG
