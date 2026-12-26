#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
WRAPPER="/tmp/zig-cc-arm64-win.sh"
cat <<'EOF' > "$WRAPPER"
#!/bin/sh
args=""
for a in "$@"; do
    case "$a" in
        -nolibc|-lmsvcrt|-lmingw32|-lmingwex|--unwindlib=libunwind|-static-libgcc) ;;
        -lsynchronization) args="$args -lapi-ms-win-core-synch-l1-2-0" ;;
        *) args="$args \"$a\"" ;;
    esac
done
eval exec zig c++ -target aarch64-windows-gnu $args
EOF
chmod +x "$WRAPPER"

CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_LINKER="$WRAPPER" \
    cargo build --release --manifest-path "$ROOT/Cargo.toml" --target aarch64-pc-windows-gnullvm -p ostat-app

mkdir -p "$ROOT/dist"
cp "$ROOT/target/aarch64-pc-windows-gnullvm/release/ostatmenus.exe" "$ROOT/dist/OStatMenus-arm64.exe"
ls -lh "$ROOT/dist/OStatMenus-arm64.exe"
