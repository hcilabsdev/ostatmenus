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

# Apple Watch Ultra (Gen 1) & Series 4–8 / SE use arm64_32 (ILP32); fat-lipo arm64 + arm64_32 for universal watchOS support!
WATCH_LIB="$ROOT/target/aarch64-apple-watchos/release/libostat_mobile.a"
WATCH_SIM_LIB="$ROOT/target/aarch64-apple-watchos-sim/release/libostat_mobile.a"
if rustup toolchain list 2>/dev/null | grep -q '^nightly'; then
    echo "==> Building arm64_32-apple-watchos (Apple Watch Ultra Gen 1 / Series 4–8 / SE)..."
    cargo +nightly build --release --manifest-path "$ROOT/Cargo.toml" -p ostat-mobile ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"} -Z build-std=std,panic_abort --target arm64_32-apple-watchos
    mkdir -p "$ROOT/target/watchos-universal"
    lipo -create \
        "$ROOT/target/aarch64-apple-watchos/release/libostat_mobile.a" \
        "$ROOT/target/arm64_32-apple-watchos/release/libostat_mobile.a" \
        -output "$ROOT/target/watchos-universal/libostat_mobile.a"
    WATCH_LIB="$ROOT/target/watchos-universal/libostat_mobile.a"

    echo "==> Building x86_64-apple-watchos-sim (universal watchOS Simulator arm64 + x86_64)..."
    cargo +nightly build --release --manifest-path "$ROOT/Cargo.toml" -p ostat-mobile ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"} -Z build-std=std,panic_abort --target x86_64-apple-watchos-sim
    mkdir -p "$ROOT/target/watchos-sim-universal"
    lipo -create \
        "$ROOT/target/aarch64-apple-watchos-sim/release/libostat_mobile.a" \
        "$ROOT/target/x86_64-apple-watchos-sim/release/libostat_mobile.a" \
        -output "$ROOT/target/watchos-sim-universal/libostat_mobile.a"
    WATCH_SIM_LIB="$ROOT/target/watchos-sim-universal/libostat_mobile.a"
fi

echo "==> Creating universal OStatMobile.xcframework (8 slices, universal arm64+arm64_32 watchOS & arm64+x86_64 watchOS-sim)..."
rm -rf "$OUT"
mkdir -p "$(dirname "$OUT")"

xcodebuild -create-xcframework \
    -library "$ROOT/target/aarch64-apple-ios/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-ios-sim/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-tvos/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-tvos-sim/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-visionos/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$ROOT/target/aarch64-apple-visionos-sim/release/libostat_mobile.a" -headers "$HEADERS" \
    -library "$WATCH_LIB" -headers "$HEADERS" \
    -library "$WATCH_SIM_LIB" -headers "$HEADERS" \
    -output "$OUT"

echo "Done! Created $OUT"
