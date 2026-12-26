#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/apple-app/Frameworks/OStatMobile.xcframework"
HEADERS="$ROOT/crates/ostat-mobile/include"

echo "==> Building pure-Rust libostat_mobile.a for iOS, iPadOS, tvOS, and visionOS..."
for target in \
    aarch64-apple-ios \
    aarch64-apple-ios-sim \
    aarch64-apple-tvos \
    aarch64-apple-tvos-sim \
    aarch64-apple-visionos \
    aarch64-apple-visionos-sim; do
    cargo build --release --manifest-path "$ROOT/Cargo.toml" -p ostat-mobile --target "$target"
done

echo "==> Creating universal OStatMobile.xcframework (6 slices)..."
rm -rf "$OUT"
mkdir -p "$(dirname "$OUT")"

xcodebuild -create-xcframework \
    -library "$ROOT/target/aarch64-apple-ios/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-ios-sim/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-tvos/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-tvos-sim/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-visionos/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-visionos-sim/release/libostat_mobile.a" -headers "$HEADERS" \
    -output "$OUT"

echo "Done! Created $OUT"
