#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/apple-app/Frameworks/OStatMobile.xcframework"
HEADERS="$ROOT/crates/ostat-mobile/include"

EDITION="power"
CARGO_FLAGS=()
if [[ "${1:-}" == "--store" ]]; then
    EDITION="store"
    CARGO_FLAGS=(--no-default-features --features store)
fi

echo "==> Building pure-Rust libostat_mobile.a ($EDITION edition) for iOS, iPadOS, tvOS, visionOS, and watchOS..."
for target in \
    aarch64-apple-ios \
    aarch64-apple-ios-sim \
    aarch64-apple-tvos \
    aarch64-apple-tvos-sim \
    aarch64-apple-visionos \
    aarch64-apple-visionos-sim \
    aarch64-apple-watchos \
    aarch64-apple-watchos-sim; do
    cargo build --release --manifest-path "$ROOT/Cargo.toml" -p ostat-mobile ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"} --target "$target"
done

echo "==> Creating universal OStatMobile.xcframework (8 slices)..."
rm -rf "$OUT"
mkdir -p "$(dirname "$OUT")"

xcodebuild -create-xcframework \
    -library "$ROOT/target/aarch64-apple-ios/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-ios-sim/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-tvos/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-tvos-sim/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-visionos/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-visionos-sim/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-watchos/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-watchos-sim/release/libostat_mobile.a" -headers "$HEADERS" \
    -output "$OUT"

echo "Done! Created $OUT"
