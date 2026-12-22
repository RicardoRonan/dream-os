#!/usr/bin/env bash
# Dream OS - keep GTK 3/4 radius and window-control overrides after a COSMIC rewrite.
#
# COSMIC rewrites ~/.config/gtk-{3,4}.0/gtk.css whenever the theme or accent
# changes, and those files only contain colours. This script appends marked
# override blocks and can install a systemd user timer that re-applies them.
# User-space only. Idempotent.
#
# Usage:
#   scripts/gtk-radius.sh apply          # append/update both blocks
#   scripts/gtk-radius.sh install-watch  # apply + install the timer
#   scripts/gtk-radius.sh controls-off   # drop only the window-control block
#   scripts/gtk-radius.sh remove         # drop both blocks and the timer
set -euo pipefail

SELF="$(readlink -f "${BASH_SOURCE[0]}")"
HERE="$(dirname "$SELF")"
REPO="$(cd "$HERE/.." && pwd)"
CSS_RADIUS="$REPO/configs/gtk/gtk-radius.css"
CSS_CONTROLS_GTK3="$REPO/configs/gtk/gtk3-window-controls.css"
CSS_CONTROLS_GTK4="$REPO/configs/gtk/gtk4-window-controls.css"
[ -f "$HERE/gtk-radius.css" ] && CSS_RADIUS="$HERE/gtk-radius.css"
[ -f "$HERE/gtk3-window-controls.css" ] && CSS_CONTROLS_GTK3="$HERE/gtk3-window-controls.css"
[ -f "$HERE/gtk4-window-controls.css" ] && CSS_CONTROLS_GTK4="$HERE/gtk4-window-controls.css"

BEGIN_RADIUS='/* >>> dream-os-radius (managed by scripts/gtk-radius.sh) >>> */'
END_RADIUS='/* <<< dream-os-radius <<< */'
BEGIN_CONTROLS='/* >>> dream-os-controls (managed by scripts/gtk-radius.sh) >>> */'
END_CONTROLS='/* <<< dream-os-controls <<< */'
BLOCKS=(
  "radius|$BEGIN_RADIUS|$END_RADIUS|$CSS_RADIUS"
  "controls|$BEGIN_CONTROLS|$END_CONTROLS|controls"
)
TARGETS=(
  "$HOME/.config/gtk-3.0/gtk.css"
  "$HOME/.config/gtk-4.0/gtk.css"
)
UNIT_DIR="$HOME/.config/systemd/user"
STATE_DIR="$HOME/.local/share/dream-os"
MODE_FILE="$HOME/.config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark"
QUIET=0

say() { [ "$QUIET" = 1 ] || printf '%s\n' "$*"; }

link_marker() {
  case "$1" in
    *gtk-3.0*) printf '%s' "$STATE_DIR/gtk-3.0.link-target" ;;
    *gtk-4.0*) printf '%s' "$STATE_DIR/gtk-4.0.link-target" ;;
    *) printf '' ;;
  esac
}

# COSMIC points both gtk.css files at the same generated theme file. Replace
# the symlink with a regular file that imports that theme, so each GTK version
# can carry its own managed blocks.
unwrap_link() {
  local file="$1" target marker tmp cleaned
  [ -L "$file" ] || return 0
  target="$(readlink -f "$file")"
  marker="$(link_marker "$file")"
  [ -n "$marker" ] || return 0
  mkdir -p "$STATE_DIR"
  printf '%s\n' "$target" > "$marker"
  if [ -f "$target" ]; then
    cleaned="$(strip_from_text "$(cat "$target")" "$BEGIN_RADIUS" "$END_RADIUS")"
    cleaned="$(strip_from_text "$cleaned" "$BEGIN_CONTROLS" "$END_CONTROLS")"
    printf '%s\n' "$cleaned" > "$target"
  fi
  tmp="${file}.dream-os.$$"
  printf '@import "%s";\n' "$target" > "$tmp"
  mv "$tmp" "$file"
  say "gtk-radius: unwrapped $file from $target"
}

strip_from_text() {
  local text="$1" begin="$2" end="$3"
  printf '%s\n' "$text" | awk -v b="$begin" -v e="$end" '
    $0 == b { skip = 1; next }
    $0 == e { skip = 0; next }
    !skip
  '
}

strip_block() {
  local file="$1" begin="$2" end="$3"
  [ -f "$file" ] || return 0
  strip_from_text "$(cat "$file")" "$begin" "$end"
}

apply_one() {
  local file="$1" current expected entry name begin end css body
  mkdir -p "$(dirname "$file")"
  unwrap_link "$file"
  touch "$file"
  current="$(cat "$file")"
  expected="$current"

  # Strip every block before appending any. Command substitution then trims the
  # separators left behind, so an unchanged file compares equal and older files
  # lose the blank lines they collected.
  for entry in "${BLOCKS[@]}"; do
    IFS='|' read -r name begin end css <<< "$entry"
    expected="$(strip_from_text "$expected" "$begin" "$end")"
  done

  for entry in "${BLOCKS[@]}"; do
    IFS='|' read -r name begin end css <<< "$entry"
    if [ "$css" = controls ]; then
      # Window controls are opt-in: only `just window-controls` writes this
      # state file, and its revert deletes it.
      [ -f "$STATE_DIR/window-controls.state" ] || continue
      case "$file" in
        *gtk-3.0*) css="$CSS_CONTROLS_GTK3" ;;
        *gtk-4.0*) css="$CSS_CONTROLS_GTK4" ;;
        *) echo "gtk-radius: unknown target $file" >&2; exit 1 ;;
      esac
    fi
    [ -f "$css" ] || { echo "gtk-radius: missing $css" >&2; exit 1; }
    body="$(cat "$css")"
    # The glyph colours are tuned for dark headers; use the same light-mode
    # colours as the -light icon variants from scripts/window-controls.sh.
    if [ "$name" = controls ] && [ "$(tr -d '[:space:]' < "$MODE_FILE" 2>/dev/null)" = false ]; then
      body="$(printf '%s\n' "$body" | sed 's/#CCCCCC/#5A5A5A/g; s/#FF6B6B/#D93025/g')"
    fi
    expected="$(printf '%s\n\n%s\n%s\n%s' "$expected" "$begin" "$body" "$end")"
  done

  if [ "$expected" = "$current" ]; then
    return 0
  fi
  printf '%s\n' "$expected" > "$file"
  say "gtk-radius: updated $file"
}

apply_all() {
  local f
  for f in "${TARGETS[@]}"; do
    apply_one "$f"
  done
}

install_watch() {
  mkdir -p "$UNIT_DIR" "$STATE_DIR"
  cp -f "$SELF" "$STATE_DIR/gtk-radius.sh"
  cp -f "$CSS_RADIUS" "$STATE_DIR/gtk-radius.css"
  cp -f "$CSS_CONTROLS_GTK3" "$STATE_DIR/gtk3-window-controls.css"
  cp -f "$CSS_CONTROLS_GTK4" "$STATE_DIR/gtk4-window-controls.css"
  chmod +x "$STATE_DIR/gtk-radius.sh"

  cat > "$UNIT_DIR/dream-os-gtk-radius.service" <<'EOF'
[Unit]
Description=Dream OS - restore GTK radius and window controls

[Service]
Type=oneshot
ExecStart=/usr/bin/env bash %h/.local/share/dream-os/gtk-radius.sh apply --quiet
EOF

  # A timer, not a path unit. The path unit watched the same files the service
  # writes, which could hit systemd's start limit and leave the blocks missing.
  cat > "$UNIT_DIR/dream-os-gtk-radius.timer" <<'EOF'
[Unit]
Description=Dream OS - periodically restore GTK overrides

[Timer]
OnBootSec=1min
OnUnitActiveSec=2min
Unit=dream-os-gtk-radius.service

[Install]
WantedBy=timers.target
EOF

  if command -v systemctl >/dev/null 2>&1 && systemctl --user show-environment >/dev/null 2>&1; then
    systemctl --user daemon-reload
    systemctl --user disable --now dream-os-gtk-radius.path 2>/dev/null || true
    rm -f "$UNIT_DIR/dream-os-gtk-radius.path"
    if systemctl --user is-enabled dream-os-appearance.timer >/dev/null 2>&1; then
      # The appearance sync already re-applies these blocks on the same cadence.
      systemctl --user disable --now dream-os-gtk-radius.timer 2>/dev/null || true
      say "gtk-radius: kept up to date by dream-os-appearance.timer"
    else
      systemctl --user enable --now dream-os-gtk-radius.timer
      say "gtk-radius: timer enabled (dream-os-gtk-radius.timer)"
    fi
  else
    say "gtk-radius: no user systemd session; run 'scripts/gtk-radius.sh apply' after theme changes"
  fi
}

remove_selected() {
  local keep_radius="$1" f marker stripped
  for f in "${TARGETS[@]}"; do
    marker="$(link_marker "$f")"
    if [ "$keep_radius" = 0 ] && [ -f "$marker" ]; then
      ln -sfn "$(cat "$marker")" "$f"
      rm -f "$marker"
      say "gtk-radius: restored symlink $f"
      continue
    fi
    [ -f "$f" ] || continue
    stripped="$(cat "$f")"
    if [ "$keep_radius" = 0 ]; then
      stripped="$(strip_from_text "$stripped" "$BEGIN_RADIUS" "$END_RADIUS")"
    fi
    stripped="$(strip_from_text "$stripped" "$BEGIN_CONTROLS" "$END_CONTROLS")"
    printf '%s\n' "$stripped" > "$f"
    say "gtk-radius: cleaned $f"
  done
}

remove_all() {
  remove_selected 0
  if command -v systemctl >/dev/null 2>&1 && systemctl --user show-environment >/dev/null 2>&1; then
    systemctl --user disable --now dream-os-gtk-radius.path 2>/dev/null || true
    systemctl --user disable --now dream-os-gtk-radius.timer 2>/dev/null || true
    systemctl --user daemon-reload
  fi
  rm -f "$UNIT_DIR/dream-os-gtk-radius.path" "$UNIT_DIR/dream-os-gtk-radius.timer" "$UNIT_DIR/dream-os-gtk-radius.service"
  rm -f "$STATE_DIR/gtk-radius.sh" "$STATE_DIR/gtk-radius.css" \
    "$STATE_DIR/gtk3-window-controls.css" "$STATE_DIR/gtk4-window-controls.css"
  rmdir "$STATE_DIR" 2>/dev/null || true
  say "gtk-radius: watch removed"
}

cmd="apply"
for arg in "$@"; do
  case "$arg" in
    --quiet|-q) QUIET=1 ;;
    apply|install-watch|controls-off|remove) cmd="$arg" ;;
    *) echo "gtk-radius: unknown argument: $arg" >&2; exit 2 ;;
  esac
done

case "$cmd" in
  apply) apply_all ;;
  install-watch) apply_all; install_watch ;;
  controls-off) remove_selected 1 ;;
  remove) remove_all ;;
esac
