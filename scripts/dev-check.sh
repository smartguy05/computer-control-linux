#!/usr/bin/env bash
# What CI runs. Run before every commit.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
# The overlay extension's pure logic (skipped where gjs is not installed).
if command -v gjs >/dev/null; then
  gjs -m extension/tests/geometry.test.js
  gjs -m extension/tests/look.test.js
  gjs -m extension/tests/own.test.js
fi
