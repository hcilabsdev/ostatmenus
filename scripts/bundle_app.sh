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

cat > "$APP_DIR/Contents/Info.plist" <<'EOF'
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
    <string>4</string>
    <key>CFBundleShortVersionString</key>
    <string>0.3.1</string>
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

codesign --force --deep --sign - "$APP_DIR" >/dev/null 2>&1 || true

echo "Done! Launch with: open \"$APP_DIR\""
