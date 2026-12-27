#!/usr/bin/env bash
# Build a clean Debian / Ubuntu (.deb) package for OpenStatMenus (amd64 or arm64).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="${1:-0.3.2}"
ARCH="${2:-$(dpkg --print-architecture 2>/dev/null || echo arm64)}"
BIN="${3:-$ROOT/target/release/ostatmenus}"
STAGE="/tmp/ostat-deb-${VERSION}-${ARCH}"
OUT="$ROOT/dist/openstatmenus_${VERSION}_${ARCH}.deb"

mkdir -p "$ROOT/dist"
rm -rf "$STAGE"
mkdir -p \
  "$STAGE/DEBIAN" \
  "$STAGE/usr/bin" \
  "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/gnome-shell/extensions" \
  "$STAGE/usr/share/openstatmenus/skills/openstatmenus" \
  "$STAGE/usr/share/doc/openstatmenus"

cp "$BIN" "$STAGE/usr/bin/ostatmenus"
chmod 0755 "$STAGE/usr/bin/ostatmenus"
cp "$ROOT/packaging/deb/openstatmenus.desktop" "$STAGE/usr/share/applications/openstatmenus.desktop"
cp "$ROOT/assets/ostatmenus-256.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/openstatmenus.png"
cp -R "$ROOT/gnome-extension/ostatmenus@ostatmenus.org" "$STAGE/usr/share/gnome-shell/extensions/"
cp "$ROOT/skills/openstatmenus/SKILL.md" "$STAGE/usr/share/openstatmenus/skills/openstatmenus/SKILL.md"
cp "$ROOT/LICENSE" "$ROOT/NOTICE" "$ROOT/PRIVACY.md" "$STAGE/usr/share/doc/openstatmenus/"

cat > "$STAGE/DEBIAN/control" <<EOF
Package: openstatmenus
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Depends: libc6 (>= 2.31), libsqlite3-0
Maintainer: OpenStatMenus Contributors <https://github.com/hcilabsdev/ostatmenus>
Homepage: https://github.com/hcilabsdev/ostatmenus
Description: Pure-Rust system monitor, triage playbook, network analyzer & MCP server
 Clean-room pure-Rust system monitor featuring a 24-bit Braille TUI, GNOME Shell
 extension, 10-step First-5-Minutes USE triage playbook, storage treemap, open
 ports & file locks Sankey, Network Analyzer, native iPerf3, hardware benchmarks,
 12-language i18n, and a zero-dependency MCP server + bundled Agent Skills.
EOF

dpkg-deb --build --root-owner-group "$STAGE" "$OUT"
rm -rf "$STAGE"
echo "Built $OUT"
