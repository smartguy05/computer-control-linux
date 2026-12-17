# cc-embed

Implements `cc_core::traits::Embedder`: turns a sentence into a vector, so memories can be found by meaning.

- `LocalEmbedder::load(dir)`: bge-small-en-v1.5 (quantized, English) with `fastembed` on ONNX Runtime. Runs on
  the CPU and never uses the network.
- The model files live in `~/.local/share/cclinux/models/bge-small-en-v1.5` (`scripts/download-models.sh`).
  Without them, memory compares words only.
- ONNX Runtime is downloaded when the crate is first built, and linked into the binary.

Test: `cargo test --release -p cc-embed -- --ignored --nocapture` measures search quality and the learning check
with the real model. Run it after changing `core/src/memory/{select,cue}.rs`.
