#!/usr/bin/env bash
# Dream OS - build/install the optional Active Window applet, then re-apply
# the panel so the app name appears next to the logo. User-space only.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="${XDG_CACHE_HOME:-$HOME/.cache}/dream-os/active-window"
BIN="$HOME/.local/bin/cosmic-ext-applet-active-window"
APPID="com.github.sammyfischer.ActiveWindowApplet"
APPS="$HOME/.local/share/applications"
ICONS="$HOME/.local/share/icons/hicolor/512x512/apps"

for cmd in git cargo pkg-config; do
  command -v "$cmd" >/dev/null 2>&1 || {
    echo "Missing $cmd. Install Rust (https://rustup.rs) and the COSMIC build deps:" >&2
    echo "  sudo apt install build-essential git pkg-config libwayland-dev wayland-protocols \\" >&2
    echo "    libxkbcommon-dev libudev-dev libfontconfig-dev libfreetype-dev libexpat1-dev libdbus-1-dev" >&2
    exit 1
  }
done

for module in wayland-client xkbcommon fontconfig freetype2; do
  pkg-config --exists "$module" || {
    echo "Missing pkg-config module: $module" >&2
    echo "Install: sudo apt install libwayland-dev libxkbcommon-dev libfontconfig-dev libfreetype-dev" >&2
    exit 1
  }
done

mkdir -p "$(dirname "$SRC")"
if [ ! -d "$SRC/.git" ]; then
  git clone --depth 1 https://github.com/sammyfischer/cosmic-ext-applet-active-window "$SRC"
fi

# The upstream rust-toolchain asks for a future pin; build with stable.
if command -v rustup >/dev/null 2>&1; then
  rustup toolchain install stable --profile minimal >/dev/null 2>&1 || true
  export RUSTUP_TOOLCHAIN=stable
fi

(
  cd "$SRC"
  cargo build --release
)

install -Dm0755 "$SRC/target/release/cosmic-ext-applet-active-window" "$BIN"
install -Dm0644 "$SRC/target/xdgen/app.desktop" "$APPS/$APPID.desktop"
install -Dm0644 "$SRC/resources/512x512.png" "$ICONS/$APPID.png"
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true

bash "$REPO/scripts/appearance.sh" panel
pkill -x cosmic-panel 2>/dev/null || true
echo "Active Window installed; panel layout re-applied."
