#!/usr/bin/env bash
set -euo pipefail

# Build, Developer ID sign (Hardened Runtime + timestamp), Apple-notarize,
# staple, and Gatekeeper-verify OpenStatMenus macOS DMG & ZIP releases.
#
# Auth options (provide either a stored notarytool keychain profile OR an ASC API key):
#   OSTAT_NOTARY_PROFILE="ostatmenus-notary" ./scripts/notarize_macos.sh 0.3.2
# or:
#   OSTAT_ASC_KEY=~/.appstoreconnect/private_keys/AuthKey_XXXX.p8 \
#   OSTAT_ASC_KEY_ID=XXXX \
#   OSTAT_ASC_ISSUER=YYYY \
#   ./scripts/notarize_macos.sh 0.3.2

VERSION="${1:-0.3.2}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${OSTAT_RELEASE_DIR:-/tmp/ostat-release-v${VERSION}}"
mkdir -p "$OUT"

IDENTITY="${OSTAT_CODESIGN_IDENTITY:-}"
if [ -z "$IDENTITY" ]; then
    IDENTITY="$(security find-identity -v -p codesigning 2>/dev/null \
        | sed -n 's/.*"Developer ID Application: \([^"]*\)".*/Developer ID Application: \1/p' \
        | head -n 1 || true)"
fi
if [ -z "$IDENTITY" ]; then
    echo "Error: No 'Developer ID Application' identity found in keychain." >&2
    echo "Provision one via CLI with scripts/create_developer_id_cert.py or Xcode -> Accounts -> Manage Certificates." >&2
    exit 1
fi

NOTARY_ARGS=()
if [ -n "${OSTAT_NOTARY_PROFILE:-}" ]; then
    NOTARY_ARGS=(--keychain-profile "$OSTAT_NOTARY_PROFILE")
elif [ -n "${OSTAT_ASC_KEY:-}" ] && [ -n "${OSTAT_ASC_KEY_ID:-}" ] && [ -n "${OSTAT_ASC_ISSUER:-}" ]; then
    NOTARY_ARGS=(--key "$OSTAT_ASC_KEY" --key-id "$OSTAT_ASC_KEY_ID" --issuer "$OSTAT_ASC_ISSUER")
else
    echo "Error: Set OSTAT_NOTARY_PROFILE or (OSTAT_ASC_KEY + OSTAT_ASC_KEY_ID + OSTAT_ASC_ISSUER)." >&2
    exit 1
fi

echo "==> 1. Building & Developer ID signing OStatMenus.app ($IDENTITY)..."
OSTAT_CODESIGN_IDENTITY="$IDENTITY" "$ROOT/scripts/bundle_app.sh"

echo "==> 2. Notarizing & stapling OStatMenus.app (for clean ZIP distribution)..."
TMP_ZIP="/tmp/OStatMenus-notary-app.zip"
rm -f "$TMP_ZIP"
ditto -c -k --sequesterRsrc --keepParent "$ROOT/OStatMenus.app" "$TMP_ZIP"
xcrun notarytool submit "$TMP_ZIP" "${NOTARY_ARGS[@]}" --wait
xcrun stapler staple "$ROOT/OStatMenus.app"
xcrun stapler validate "$ROOT/OStatMenus.app"
rm -f "$TMP_ZIP"

ZIP_OUT="$OUT/OpenStatMenus-v${VERSION}-macos-arm64.zip"
rm -f "$ZIP_OUT"
ditto -c -k --sequesterRsrc --keepParent "$ROOT/OStatMenus.app" "$ZIP_OUT"

echo "==> 3. Creating, signing, notarizing & stapling DMG..."
STAGE="/tmp/ostat-dmg-stage"
DMG_OUT="$OUT/OpenStatMenus-v${VERSION}-macos-arm64.dmg"
rm -rf "$STAGE" "$DMG_OUT"
mkdir -p "$STAGE"
cp -a "$ROOT/OStatMenus.app" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "OpenStatMenus v${VERSION}" -srcfolder "$STAGE" -ov -format UDZO "$DMG_OUT"
codesign --force --timestamp --sign "$IDENTITY" "$DMG_OUT"
xcrun notarytool submit "$DMG_OUT" "${NOTARY_ARGS[@]}" --wait
xcrun stapler staple "$DMG_OUT"
xcrun stapler validate "$DMG_OUT"

echo "==> 4. Gatekeeper verification (spctl)..."
spctl -a -vvv -t exec "$ROOT/OStatMenus.app"
spctl -a -vvv -t open --context context:primary-signature "$DMG_OUT"

echo "==> Done! Signed & notarized artifacts:"
shasum -a 256 "$DMG_OUT" "$ZIP_OUT"
