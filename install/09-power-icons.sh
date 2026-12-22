#!/usr/bin/env bash
# Dream OS - clearer power/session icons via a small override theme (inherits Papirus).
# User-space only. Idempotent.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEST="$HOME/.local/share/icons/DreamOS"

rm -rf "$DEST"
mkdir -p "$DEST"
cp -a "$REPO/assets/icons/DreamOS/." "$DEST/"
if [ -d "$HOME/.local/share/icons/WhiteSur-grey-dark" ]; then
  bash "$REPO/scripts/icon-map.sh" >/dev/null 2>&1 || true
fi
gtk-update-icon-cache -f -t "$DEST" >/dev/null 2>&1 || true

TK="$HOME/.config/cosmic/com.system76.CosmicTk/v1"
mkdir -p "$TK"
# Keep an icon theme chosen by `just window-controls` (DreamOS-Monochrome
# carries the custom window buttons and inherits DreamOS).
ICON_THEME=DreamOS
OVERRIDE="$HOME/.local/share/dream-os/icon-theme"
if [ -s "$OVERRIDE" ]; then
  t="$(tr -d '[:space:]' < "$OVERRIDE")"
  [ -d "$HOME/.local/share/icons/$t" ] && ICON_THEME="$t"
fi
printf '"%s"\n' "$ICON_THEME" > "$TK/icon_theme"
gsettings set org.gnome.desktop.interface icon-theme "$ICON_THEME" 2>/dev/null || true

pkill -x cosmic-panel 2>/dev/null || true
pkill -f '^cosmic-app-library$' 2>/dev/null || true
echo "Icon theme set to $ICON_THEME (WhiteSur + Papirus + clearer lock/log-out/suspend/reboot/shutdown)."
