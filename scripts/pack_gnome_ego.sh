#!/usr/bin/env bash
# Package GNOME Shell extension zip ready for upload to https://extensions.gnome.org
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
EXT_DIR="$ROOT/gnome-extension/ostatmenus@ostatmenus.org"
OUT="$ROOT/dist/ostatmenus@ostatmenus.org.shell-extension.zip"
mkdir -p "$ROOT/dist"
rm -f "$OUT"
(cd "$EXT_DIR" && zip -qr "$OUT" .)
echo "Packaged GNOME Extensions bundle → $OUT"
