#!/usr/bin/env bash
# Install (or update) the GNOME Shell overlay extension: the status pill, captions,
# highlights and review cards. On Wayland, GNOME loads a newly installed extension
# only after you log out and back in; updates to an installed one too.
set -euo pipefail
cd "$(dirname "$0")/.."
UUID="cclinux-overlay@cclinux.dev"
OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT
gnome-extensions pack --force --out-dir "$OUT" "extension/$UUID" \
  --extra-source=pill.js --extra-source=annotations.js --extra-source=card.js --extra-source=clipboard.js --extra-source=dbus.js --extra-source=image_card.js --extra-source=privacy.js \
  --extra-source=geometry.js --extra-source=look.js --extra-source=own.js --extra-source=pointer.js --extra-source=tooltip.js
gnome-extensions install --force "$OUT/$UUID.shell-extension.zip"
if gnome-extensions enable "$UUID" 2>/dev/null; then
  echo "Enabled $UUID."
else
  echo "Installed $UUID. Log out and back in, then run: gnome-extensions enable $UUID"
fi
