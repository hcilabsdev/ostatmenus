#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_DIR="$ROOT/OStatMenus.app"
BIN_SRC="$ROOT/target/release/ostatmenus"
ICONSET_DIR="$ROOT/target/OStatMenus.iconset"

echo "Building OStatMenus (release)..."
cargo build --release --manifest-path "$ROOT/Cargo.toml"

echo "Installing Liquid Glass AppIcon.icns..."
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
if [ -f "$ROOT/assets/AppIcon.icns" ]; then
    cp "$ROOT/assets/AppIcon.icns" "$APP_DIR/Contents/Resources/AppIcon.icns"
else
    rm -rf "$ICONSET_DIR"
    "$BIN_SRC" generate-icon "$ICONSET_DIR"
    iconutil -c icns "$ICONSET_DIR" -o "$APP_DIR/Contents/Resources/AppIcon.icns"
fi

echo "Packaging $APP_DIR..."
rm -f "$APP_DIR/Contents/MacOS/OStatMenus"
cp "$BIN_SRC" "$APP_DIR/Contents/MacOS/OStatMenus"
chmod +x "$APP_DIR/Contents/MacOS/OStatMenus"

VERSION="$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -n 1)"
VERSION="${VERSION:-0.3.3}"
BUILD_NUM="$(grep -m1 'CFBundleVersion' -A1 "$ROOT/apple-app/Info.plist" | sed -n 's/.*<string>\([0-9]*\)<\/string>.*/\1/p' || true)"
BUILD_NUM="${BUILD_NUM:-8}"

cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>OpenStatMenus</string>
    <key>CFBundleLocalizations</key>
    <array>
        <string>en</string><string>es</string><string>pt-BR</string><string>fr</string>
        <string>de</string><string>ja</string><string>zh-Hans</string><string>ko</string>
        <string>it</string><string>nl</string><string>pl</string><string>ru</string>
    </array>
    <key>CFBundleDisplayName</key>
    <string>OpenStatMenus</string>
    <key>CFBundleIdentifier</key>
    <string>org.ostatmenus.app</string>
    <key>CFBundleVersion</key>
    <string>${BUILD_NUM}</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleExecutable</key>
    <string>OStatMenus</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

IDENTITY="${OSTAT_CODESIGN_IDENTITY:-}"
if [ -z "$IDENTITY" ]; then
    IDENTITY="$(security find-identity -v -p codesigning 2>/dev/null \
        | sed -n 's/.*"Developer ID Application: \([^"]*\)".*/Developer ID Application: \1/p' \
        | head -n 1 || true)"
fi

if [ -n "$IDENTITY" ]; then
    echo "Signing $APP_DIR with Hardened Runtime ($IDENTITY)..."
    codesign --force --deep --options runtime --timestamp --sign "$IDENTITY" "$APP_DIR"
    codesign --verify --deep --strict --verbose=2 "$APP_DIR"
else
    echo "Ad-hoc signing $APP_DIR (no Developer ID Application identity found)..."
    codesign --force --deep --sign - "$APP_DIR" >/dev/null 2>&1 || true
fi

echo "Done! Launch with: open \"$APP_DIR\""
