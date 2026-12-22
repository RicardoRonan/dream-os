#!/usr/bin/env bash
# Dream OS - remove user-space files. Backups are left in place.
# System packages (Papirus, niri, DMS, ...) are NOT removed - do that with your package manager.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CFG="$HOME/.config/cosmic"
STATE_DIR="$HOME/.local/share/dream-os"
UNITS="$HOME/.config/systemd/user"

say() { printf '%s\n' "$*"; }

# ---- undo live changes while their state files still exist -----------------
if [ -f "$STATE_DIR/window-controls.state" ]; then
  bash "$ROOT/scripts/window-controls.sh" revert || true
fi

# ---- stop and disable units before deleting them ---------------------------
# systemctl refuses to disable a unit whose file is already gone, which leaves
# it running with a dangling symlink.
if command -v systemctl >/dev/null 2>&1; then
  for unit in dream-os-session-save.timer \
              dream-os-appearance.timer dream-os-appearance.path \
              dream-os-gtk-radius.timer dream-os-gtk-radius.path \
              dream-os-mouse-buttons.service dream-os-bt-sbc-xq.service; do
    systemctl --user disable --now "$unit" 2>/dev/null || true
  done
fi

bash "$ROOT/scripts/gtk-radius.sh" remove 2>/dev/null || true

# ---- files -----------------------------------------------------------------
rm -fv "$UNITS/dream-os-session-save.service" "$UNITS/dream-os-session-save.timer" \
       "$UNITS/dream-os-gtk-radius.service" "$UNITS/dream-os-gtk-radius.timer" \
       "$UNITS/dream-os-gtk-radius.path" \
       "$UNITS/dream-os-appearance.service" "$UNITS/dream-os-appearance.timer" \
       "$UNITS/dream-os-appearance.path" \
       "$UNITS/dream-os-mouse-buttons.service" "$UNITS/dream-os-bt-sbc-xq.service"
if command -v systemctl >/dev/null 2>&1; then
  systemctl --user daemon-reload 2>/dev/null || true
fi

# Keep ~/.config/dream-os/backups: those are the user's own files.
rm -fv "$HOME/.config/dream-os/session-apps"
rmdir "$HOME/.config/dream-os" 2>/dev/null || true
rm -rfv "$STATE_DIR"

rm -fv "$HOME/.local/bin/session-save.sh" "$HOME/.local/bin/session-restore.sh" \
       "$HOME/.local/bin/waycorner" "$HOME/.local/bin/dream-os-mouse-buttons" \
       "$HOME/.local/bin/dream-os-bt-sbc-xq"
# Locally patched COSMIC binaries shadow the packaged ones, so leaving any
# behind would pin an old compositor or panel across system updates.
rm -fv "$HOME/.local/bin/cosmic-panel" "$HOME/.local/bin/cosmic-comp" \
       "$HOME/.local/bin/cosmic-launcher" "$HOME/.local/bin/cosmic-app-library"
rm -rfv "$HOME/.config/waycorner" "$HOME/.local/share/icons/DreamOS" \
        "$HOME/.local/share/icons/DreamOS-Monochrome"
rm -fv "$HOME/.config/environment.d/dream-os.conf" \
       "$HOME/.config/autostart/dream-os-session.desktop" \
       "$HOME/.config/autostart/waycorner.desktop"

# ---- do not leave settings pointing at the deleted icon theme --------------
for f in "$CFG/com.system76.CosmicTk/v1/icon_theme" \
         "$CFG"/com.system76.CosmicTheme.{Dark,Light}{,.Builder}/v2/icon_theme; do
  if grep -qs '^"DreamOS' "$f"; then
    printf '"Cosmic"\n' > "$f"
  fi
done
case "$(gsettings get org.gnome.desktop.interface icon-theme 2>/dev/null || true)" in
  "'DreamOS"*) gsettings set org.gnome.desktop.interface icon-theme Cosmic 2>/dev/null || true ;;
esac
for f in "$HOME/.config/gtk-3.0/settings.ini" "$HOME/.config/gtk-4.0/settings.ini"; do
  [ -f "$f" ] && sed -i 's/^gtk-icon-theme-name=DreamOS.*/gtk-icon-theme-name=Cosmic/' "$f"
done

say ""
say "Removed Dream OS user files. Log out and back in to finish."
say "Your backups are in ~/.config/dream-os/backups and beside ~/.config/cosmic/com.system76.*."
say "The COSMIC colours are left as they are. To revert them, restore a"
say "com.system76.CosmicTheme.*.bak.<ts> folder or pick a theme in Settings > Appearance."
say "To revert the greeter:  bash scripts/greeter-center.sh rollback"
say "To revert boot tuning:  just boot-tune-revert"
say "To remove the rice session:  just rice-remove  (then remove sway/waybar or niri/dms with your package manager)"
