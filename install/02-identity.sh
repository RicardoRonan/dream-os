#!/usr/bin/env bash
# Dream OS - Phase 2: identity (wallpaper, cursors, icons, terminal font).
# User-space only. Idempotent.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CFG="$HOME/.config"
TK="$CFG/cosmic/com.system76.CosmicTk/v1"
mkdir -p "$TK"

# ---- wallpaper -------------------------------------------------------------
BG="$HOME/.local/share/backgrounds/dream-os"
mkdir -p "$BG"
for f in "$REPO"/assets/wallpapers/*; do
  [ -e "$f" ] && cp -f "$f" "$BG/"
done

write_bg() {
  local dir="$1" source="$2"
  mkdir -p "$dir"
  for key in all base; do
    cat > "$dir/$key" <<EOF
(
    output: "all",
    source: Path("$source"),
    filter_by_theme: false,
    rotation_frequency: 300,
    transition_duration: 500,
    filter_method: Lanczos,
    scaling_mode: Zoom,
    sampling_method: Alphanumeric,
)
EOF
  done
  echo "true" > "$dir/same-on-all"
  echo "[]" > "$dir/backgrounds"
}

# COSMIC 1.12 uses per-mode backgrounds; the theme bundle carries its own copy
# so switching themes cannot reintroduce the old image.
write_bg "$CFG/cosmic/com.system76.CosmicBackground.Dark/v1"  "$BG/dream-os-dark.png"
write_bg "$CFG/cosmic/com.system76.CosmicBackground.Light/v1" "$BG/dream-os-light.png"
write_bg "$CFG/cosmic/com.system76.CosmicBackground/v1"       "$BG/dream-os-dark.png"
for mode in dark light; do
  dir="$CFG/cosmic/com.system76.CosmicThemeBundle.dream-os-$mode.Background/v1"
  [ -d "$dir" ] && write_bg "$dir" "$BG/dream-os-$mode.png"
done

# cosmic-greeter reads the current wallpaper from the state store, separately
# from the desktop's per-mode config. Keep the login screen on its own blurred
# image so the desktop stays sharp.
STATE="$HOME/.local/state/cosmic/com.system76.CosmicBackground/v1"
mkdir -p "$STATE"
output="$(sed -n 's/^\[("\([^"]*\)".*/\1/p' "$STATE/wallpapers" 2>/dev/null | head -1 || true)"
[ -n "$output" ] || output="eDP-1"
printf '[("%s", Path("%s"))]\n' "$output" "$BG/dream-os-login.png" > "$STATE/wallpapers"
echo "Wallpaper installed -> $BG (dark + light + blurred login backdrop)."

# ---- cursors (Vimix) -------------------------------------------------------
find_cursor() {
  for d in "$HOME/.local/share/icons/Vimix-cursors" "$HOME/.icons/Vimix-cursors"; do
    [ -d "$d" ] && { echo "$d"; return 0; }
  done
  return 1
}
if ! find_cursor >/dev/null; then
  echo "Downloading Vimix cursors..."
  tmp="$(mktemp -d)"
  if curl -fsSL -o "$tmp/vimix.tar.gz" \
      https://github.com/vinceliuice/Vimix-cursors/archive/refs/heads/master.tar.gz; then
    tar xf "$tmp/vimix.tar.gz" -C "$tmp"
    ( cd "$tmp/Vimix-cursors-master" && ./install.sh >/dev/null 2>&1 ) || true
  else
    echo "WARN: could not download Vimix cursors." >&2
  fi
  rm -rf "$tmp"
fi
# appearance.sh owns the cursor, XCURSOR_* and session environment values, so
# re-running this phase cannot drop the Qt or Intel GPU settings.
bash "$REPO/scripts/appearance.sh" cursor
echo "Cursor configured (log out/in to apply to all apps)."

# ---- icons (Papirus) -------------------------------------------------------
if [ -d /usr/share/icons/Papirus ]; then
  # Recoloring system-wide icons needs root; do it if writable/privileged, else advise.
  if [ "$(id -u)" -eq 0 ] || [ -w /usr/share/icons/Papirus-Dark ]; then
    papirus-folders -C grey --theme Papirus-Dark  >/dev/null 2>&1 || true
    papirus-folders -C grey --theme Papirus-Light >/dev/null 2>&1 || true
  else
    echo "NOTE: run once with sudo to set grey folders:"
    echo "  sudo papirus-folders -C grey --theme Papirus-Dark && sudo papirus-folders -C grey --theme Papirus-Light"
  fi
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
  # Install the override theme here so the setting never points at a missing
  # theme on a fresh install (09-power-icons re-copies it later).
  if [ -d "$REPO/assets/icons/DreamOS" ] && [ ! -d "$HOME/.local/share/icons/DreamOS" ]; then
    mkdir -p "$HOME/.local/share/icons/DreamOS"
    cp -a "$REPO/assets/icons/DreamOS/." "$HOME/.local/share/icons/DreamOS/"
    if [ -d "$HOME/.local/share/icons/WhiteSur-grey-dark" ]; then
      bash "$REPO/scripts/icon-map.sh" >/dev/null 2>&1 || true
    fi
    gtk-update-icon-cache -f -t "$HOME/.local/share/icons/DreamOS" >/dev/null 2>&1 || true
  fi
  echo "Icons set to DreamOS (Papirus + grey folders)."
else
  echo "Papirus not installed yet. Run: sudo bash install/00-system-apt.sh"
fi

# Third-party installers sometimes drop a two-directory hicolor index in
# ~/.local/share/icons/hicolor. It shadows the system index and hides most
# fallback icons, so restore the full one and keep the custom 1024 app size.
HICOLOR="$HOME/.local/share/icons/hicolor"
SYS_HICOLOR="/usr/share/icons/hicolor/index.theme"
if [ -f "$HICOLOR/index.theme" ] && ! grep -q '^\[scalable/apps\]' "$HICOLOR/index.theme"; then
  cp -a "$HICOLOR/index.theme" "$HICOLOR/index.theme.bak.$(date +%Y%m%d-%H%M%S)"
  cp "$SYS_HICOLOR" "$HICOLOR/index.theme"
  if [ -d "$HICOLOR/1024x1024/apps" ] && ! grep -q '^\[1024x1024/apps\]' "$HICOLOR/index.theme"; then
    cat >> "$HICOLOR/index.theme" <<'EOF'

[1024x1024/apps]
Size=1024
Context=Applications
Type=Fixed
EOF
  fi
  gtk-update-icon-cache -f -t "$HICOLOR" >/dev/null 2>&1 || true
  echo "Repaired truncated hicolor icon index."
fi

# ---- fonts -----------------------------------------------------------------
# Bundle Inter (SIL OFL) so UI text looks right where SF Pro Text is absent.
if [ -d "$REPO/assets/fonts" ]; then
  mkdir -p "$HOME/.local/share/fonts"
  [ -d "$HOME/.local/share/fonts/Inter" ] || cp -r "$REPO/assets/fonts/." "$HOME/.local/share/fonts/" 2>/dev/null || true
  fc-cache -f >/dev/null 2>&1 || true
fi

# Ask fontconfig for the exact family. "fc-list | grep -q" is unreliable under
# pipefail: grep exits early and the broken pipe reads as "not found".
has_font() { [ -n "$(fc-list "$1" family 2>/dev/null)" ]; }

# UI font: keep SF Pro Text if present, otherwise Inter. The bundled variable
# font registers as "Inter Variable".
UI_FONT="SF Pro Text"
if ! has_font "$UI_FONT"; then
  UI_FONT="Inter Variable"
  has_font "Inter" && UI_FONT="Inter"
fi
cat > "$TK/interface_font" <<EOF
(
    family: "$UI_FONT",
    weight: Normal,
    stretch: Normal,
    style: Normal,
)
EOF
echo "Interface font: $UI_FONT."

# Monospace: SF Mono if present, else JetBrains Mono NF, else system mono.
MONO_FONT="monospace"
if has_font "SF Mono"; then
  MONO_FONT="SF Mono"
elif has_font "JetBrainsMono Nerd Font"; then
  MONO_FONT="JetBrainsMono Nerd Font"
fi
cat > "$TK/monospace_font" <<EOF
(
    family: "$MONO_FONT",
    weight: Normal,
    stretch: Normal,
    style: Normal,
)
EOF
echo "Monospace font: $MONO_FONT."

echo "Phase 2 done."
