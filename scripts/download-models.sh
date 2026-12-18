#!/usr/bin/env bash
# Download the default local models (~235 MB) into ~/.local/share/cclinux.
#   whisper.cpp: ggml-base.en (English). Use WHISPER_MODEL=small.en or base (multilingual) to change.
#   bge-small-en-v1.5: finds memories by meaning (35 MB, runs locally).
#   piper:       en_US-lessac-medium. Browse voices at https://huggingface.co/rhasspy/piper-voices
set -euo pipefail
DATA="${XDG_DATA_HOME:-$HOME/.local/share}/cclinux"
WHISPER_MODEL="${WHISPER_MODEL:-base.en}"
VOICE_PATH="${PIPER_VOICE_PATH:-en/en_US/lessac/medium/en_US-lessac-medium}"
mkdir -p "$DATA/models/bge-small-en-v1.5" "$DATA/voices"

fetch() { # url dest
  if [ -s "$2" ]; then echo "have $(basename "$2")"; return; fi
  echo "downloading $(basename "$2")…"
  curl -fL --retry 3 -o "$2.part" "$1" && mv "$2.part" "$2"
}

fetch "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-${WHISPER_MODEL}.bin" "$DATA/models/ggml-${WHISPER_MODEL}.bin"
name="$(basename "$VOICE_PATH")"
fetch "https://huggingface.co/rhasspy/piper-voices/resolve/main/${VOICE_PATH}.onnx" "$DATA/voices/${name}.onnx"
fetch "https://huggingface.co/rhasspy/piper-voices/resolve/main/${VOICE_PATH}.onnx.json" "$DATA/voices/${name}.onnx.json"

# Pinned: stored vectors only compare with vectors from the same model.
EMBED="https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/main"
EMBED_DIR="$DATA/models/bge-small-en-v1.5"
EMBED_SHA=6c9c6101a956d62dfb5e7190c538226c0c5bb9cb27b651234b6df063ee7dbfe4
for f in tokenizer.json config.json special_tokens_map.json tokenizer_config.json; do
  fetch "$EMBED/$f" "$EMBED_DIR/$f"
done
fetch "$EMBED/onnx/model_quantized.onnx" "$EMBED_DIR/model_quantized.onnx"
if ! echo "$EMBED_SHA  $EMBED_DIR/model_quantized.onnx" | sha256sum --check --quiet; then
  rm -f "$EMBED_DIR/model_quantized.onnx"
  echo "the search model did not download correctly; run this again" >&2
  exit 1
fi
echo "models are in $DATA"
