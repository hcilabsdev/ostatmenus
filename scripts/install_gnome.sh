#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
EXT_UUID="ostatmenus@ostatmenus.org"
EXT_SRC="$ROOT/gnome-extension/$EXT_UUID"
EXT_DST="$HOME/.local/share/gnome-shell/extensions/$EXT_UUID"
BIN_DST="$HOME/.local/bin/ostatmenus"

echo "==> Checking build dependencies (Rust + libsqlite3-dev + libnotify-bin)..."
if [ -f "$HOME/.cargo/env" ]; then
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
fi

if command -v apt-get >/dev/null 2>&1; then
    MISSING_PKGS=()
    for pkg in build-essential libsqlite3-dev pkg-config curl libnotify-bin; do
        if ! dpkg -s "$pkg" >/dev/null 2>&1; then
            MISSING_PKGS+=("$pkg")
        fi
    done
    if [ "${#MISSING_PKGS[@]}" -gt 0 ]; then
        echo "Installing required packages via apt: ${MISSING_PKGS[*]}..."
        sudo apt-get update && sudo apt-get install -y "${MISSING_PKGS[@]}"
    fi
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "Rust toolchain not found. Installing rustup..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
fi

echo "==> Building pure-Rust OpenStatMenus daemon (release)..."
cargo build --release --manifest-path "$ROOT/Cargo.toml"

echo "==> Installing binary to $BIN_DST..."
mkdir -p "$HOME/.local/bin"
rm -f "$BIN_DST"
cp "$ROOT/target/release/ostatmenus" "$BIN_DST"
chmod +x "$BIN_DST"
export PATH="$HOME/.local/bin:$PATH"

echo "==> Verifying pure-Rust telemetry snapshot..."
"$BIN_DST" snapshot | head -c 200
echo ""

echo "==> Installing GNOME Shell extension to $EXT_DST..."
rm -rf "$EXT_DST"
mkdir -p "$(dirname "$EXT_DST")"
cp -r "$EXT_SRC" "$EXT_DST"

if [ -f "$ROOT/assets/ostatmenus-256.png" ]; then
    mkdir -p "$HOME/.local/share/icons/hicolor/256x256/apps" "$HOME/.local/share/applications"
    cp "$ROOT/assets/ostatmenus-256.png" "$HOME/.local/share/icons/hicolor/256x256/apps/ostatmenus.png"
    cat > "$HOME/.local/share/applications/ostatmenus.desktop" <<EOF
[Desktop Entry]
Name=OpenStatMenus
Comment=Liquid Glass Hardware & System Monitor
Exec=gnome-extensions prefs $EXT_UUID
Icon=ostatmenus
Terminal=false
Type=Application
Categories=System;Monitor;Utility;
EOF
fi

# Register XDG autostart login item so the daemon starts automatically on login
mkdir -p "$HOME/.config/autostart"
cat > "$HOME/.config/autostart/ostatmenus.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=OpenStatMenus
Comment=Pure-Rust System Monitor & Diagnostics Daemon
Exec=$BIN_DST daemon
Icon=ostatmenus
Terminal=false
X-GNOME-Autostart-enabled=true
EOF

ENABLED=0
if command -v gnome-extensions >/dev/null 2>&1; then
    if gnome-extensions enable "$EXT_UUID" 2>/dev/null; then
        ENABLED=1
    fi
fi

echo ""
echo "Done! OpenStatMenus for GNOME is installed."
echo "  - Binary:    $BIN_DST"
echo "  - Extension: $EXT_DST"
if [ "$ENABLED" -eq 1 ]; then
    echo "  - Status:    Extension enabled!"
else
    echo "  - Next step: On Wayland, log out & back in once so GNOME Shell discovers the new extension, then run:"
    echo "                 gnome-extensions enable $EXT_UUID"
    echo "               (On X11, press Alt+F2, type r, press Enter, then run the enable command.)"
fi
