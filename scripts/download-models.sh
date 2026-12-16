#!/usr/bin/env bash
# Download the default local speech models (~200 MB) into ~/.local/share/cclinux.
#   whisper.cpp: ggml-base.en (English). Use WHISPER_MODEL=small.en or base (multilingual) to change.
#   piper:       en_US-lessac-medium. Browse voices at https://huggingface.co/rhasspy/piper-voices
set -euo pipefail
DATA="${XDG_DATA_HOME:-$HOME/.local/share}/cclinux"
WHISPER_MODEL="${WHISPER_MODEL:-base.en}"
VOICE_PATH="${PIPER_VOICE_PATH:-en/en_US/lessac/medium/en_US-lessac-medium}"
mkdir -p "$DATA/models" "$DATA/voices"

fetch() { # url dest
  if [ -s "$2" ]; then echo "have $(basename "$2")"; return; fi
  echo "downloading $(basename "$2")…"
  curl -fL --retry 3 -o "$2.part" "$1" && mv "$2.part" "$2"
}

fetch "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-${WHISPER_MODEL}.bin" "$DATA/models/ggml-${WHISPER_MODEL}.bin"
name="$(basename "$VOICE_PATH")"
fetch "https://huggingface.co/rhasspy/piper-voices/resolve/main/${VOICE_PATH}.onnx" "$DATA/voices/${name}.onnx"
fetch "https://huggingface.co/rhasspy/piper-voices/resolve/main/${VOICE_PATH}.onnx.json" "$DATA/voices/${name}.onnx.json"
echo "models are in $DATA"
