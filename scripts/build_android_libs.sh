#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
JNI_DIR="$ROOT/android-app/app/src/main/jniLibs"
mkdir -p "$JNI_DIR/arm64-v8a" "$JNI_DIR/x86_64"

# Auto-detect Android NDK toolchain directory
NDK="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
if [ -z "$NDK" ] && [ -n "${ANDROID_HOME:-}" ] && [ -d "$ANDROID_HOME/ndk" ]; then
    NDK="$(ls -d "$ANDROID_HOME/ndk"/* | sort -V | tail -n 1)"
fi
if [ -z "$NDK" ] && [ -d "$HOME/Library/Android/sdk/ndk" ]; then
    NDK="$(ls -d "$HOME/Library/Android/sdk/ndk"/* | sort -V | tail -n 1)"
fi
if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then
    echo "Error: Android NDK not found. Set ANDROID_NDK_HOME or install NDK via Android Studio." >&2
    exit 1
fi

HOST_TAG="linux-x86_64"
if [ "$(uname -s)" = "Darwin" ]; then
    HOST_TAG="darwin-x86_64"
fi
BIN="$NDK/toolchains/llvm/prebuilt/$HOST_TAG/bin"

EDITION="power"
CARGO_FLAGS=()
if [[ "${1:-}" == "--store" ]]; then
    EDITION="store"
    CARGO_FLAGS=(--no-default-features --features store)
fi

# Google Play 16 KB memory page size alignment requirement (Android 15/16+)
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"

echo "==> Building libostat_mobile.so ($EDITION edition, 16KB aligned) for arm64-v8a (aarch64-linux-android)..."
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$BIN/aarch64-linux-android26-clang" \
    cargo build --release --manifest-path "$ROOT/Cargo.toml" -p ostat-mobile ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"} --target aarch64-linux-android
cp "$ROOT/target/aarch64-linux-android/release/libostat_mobile.so" "$JNI_DIR/arm64-v8a/libostat_mobile.so"

echo "==> Building libostat_mobile.so ($EDITION edition, 16KB aligned) for x86_64 (x86_64-linux-android)..."
CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$BIN/x86_64-linux-android26-clang" \
    cargo build --release --manifest-path "$ROOT/Cargo.toml" -p ostat-mobile ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"} --target x86_64-linux-android
cp "$ROOT/target/x86_64-linux-android/release/libostat_mobile.so" "$JNI_DIR/x86_64/libostat_mobile.so"

ls -lh "$JNI_DIR"/arm64-v8a/libostat_mobile.so "$JNI_DIR"/x86_64/libostat_mobile.so
