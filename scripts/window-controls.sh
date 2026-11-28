#!/usr/bin/env bash
# Dream OS - uniform thin window controls across user-space apps.
#
# Installs a small derived icon theme that inherits the current Monochrome pack
# and overrides only the four window-control glyphs. Also adds a GTK CSS block
# for hover-red close and a Firefox userChrome override when a profile exists.
# User-space only. Backs up before writing. Revert with:
#   scripts/window-controls.sh revert
set -euo pipefail

SELF="$(readlink -f "${BASH_SOURCE[0]}")"
REPO="$(cd "$(dirname "$SELF")/.." && pwd)"
SRC="$REPO/assets/icons/window-controls"
CFG="$HOME/.config/cosmic"
DECORATION="$CFG/com.system76.CosmicComp/v1/decoration_preference"
STATE_DIR="$HOME/.local/share/dream-os"
BACKUP_ROOT="$HOME/.config/dream-os/backups"
OVERRIDE="$STATE_DIR/icon-theme"
STATE="$STATE_DIR/window-controls.state"
FIREFOX_LIST="$STATE_DIR/window-controls.firefox"

BASE="${WINDOW_CONTROLS_BASE:-Cosmic-Monochrome-Dark}"
THEME="${WINDOW_CONTROLS_THEME:-DreamOS-Monochrome}"
DEST="$HOME/.local/share/icons/$THEME"
START='/* >>> dream-os-window-controls >>> */'
QUIET=0

say() { [ "$QUIET" = 1 ] || printf '%s\n' "$*"; }

icon_targets=(
  "$CFG/com.system76.CosmicTk/v1/icon_theme"
  "$CFG/com.system76.CosmicTheme.Dark/v2/icon_theme"
  "$CFG/com.system76.CosmicTheme.Light/v2/icon_theme"
  "$CFG/com.system76.CosmicTheme.Dark.Builder/v2/icon_theme"
  "$CFG/com.system76.CosmicTheme.Light.Builder/v2/icon_theme"
)

backup_live() {
  local ts dir
  ts="$(date +%Y%m%d-%H%M%S)"
  dir="$BACKUP_ROOT/window-controls-$ts"
  mkdir -p "$dir"
  cp "$HOME/.config/gtk-3.0/gtk.css" "$dir/gtk-3.0.css" 2>/dev/null || true
  cp "$HOME/.config/gtk-4.0/gtk.css" "$dir/gtk-4.0.css" 2>/dev/null || true
  cp "$OVERRIDE" "$dir/icon-theme.txt" 2>/dev/null || true
  cp "$DECORATION" "$dir/decoration_preference" 2>/dev/null || true
  cp "$CFG/com.system76.CosmicTk/v1/show_minimize" "$dir/show_minimize" 2>/dev/null || true
  cp "$CFG/com.system76.CosmicTk/v1/show_maximize" "$dir/show_maximize" 2>/dev/null || true
  cp "$STATE" "$dir/window-controls.state" 2>/dev/null || true
  say "window-controls: backup $dir"
  printf '%s\n' "$dir" > "$STATE_DIR/window-controls.last-backup"
}

write_state() {
  local prev_override prev_tk created prev_min prev_max prev_decoration
  [ -s "$OVERRIDE" ] && prev_override="$(tr -d '[:space:]' < "$OVERRIDE")" || prev_override="DreamOS"
  prev_tk="$(tr -d '[:space:]' < "$CFG/com.system76.CosmicTk/v1/icon_theme" 2>/dev/null || printf '%s' "$prev_override")"
  prev_tk="${prev_tk%\"}"; prev_tk="${prev_tk#\"}"
  prev_min="$(cat "$CFG/com.system76.CosmicTk/v1/show_minimize" 2>/dev/null || true)"
  prev_max="$(cat "$CFG/com.system76.CosmicTk/v1/show_maximize" 2>/dev/null || true)"
  prev_min="$(printf '%s' "$prev_min" | tr -d '[:space:]')"
  prev_max="$(printf '%s' "$prev_max" | tr -d '[:space:]')"
  [ -n "$prev_min" ] || prev_min=unset
  [ -n "$prev_max" ] || prev_max=unset
  prev_decoration="$(cat "$DECORATION" 2>/dev/null || true)"
  prev_decoration="$(printf '%s' "$prev_decoration" | tr -d '[:space:]')"
  [ -n "$prev_decoration" ] || prev_decoration=unset
  [ -e "$DEST" ] && created=0 || created=1
  [ -d "$STATE_DIR" ] || mkdir -p "$STATE_DIR"
  cat > "$STATE" <<EOF
PREV_OVERRIDE=$prev_override
PREV_TK=$prev_tk
CREATED_THEME=$created
BASE=$BASE
PREV_SHOW_MINIMIZE=$prev_min
PREV_SHOW_MAXIMIZE=$prev_max
PREV_DECORATION=$prev_decoration
EOF
}

install_theme() {
  mkdir -p "$DEST/scalable/actions" "$DEST/actions/symbolic"
  cat > "$DEST/index.theme" <<EOF
[Icon Theme]
Name=DreamOS Monochrome
Comment=Monochrome icons with uniform thin window controls
Inherits=$BASE
Directories=scalable/actions,actions/symbolic

[scalable/actions]
Size=16
Context=Actions
Type=Scalable

[actions/symbolic]
Size=16
Context=Actions
Type=Scalable
EOF
  local icon
  for icon in \
    window-minimize-symbolic.svg \
    window-maximize-symbolic.svg \
    window-restore-symbolic.svg \
    view-restore-symbolic.svg \
    window-close-symbolic.svg; do
    cp "$SRC/scalable/actions/$icon" "$DEST/scalable/actions/"
    cp "$SRC/scalable/actions/$icon" "$DEST/actions/symbolic/"
  done
  gtk-update-icon-cache -f -t "$DEST" >/dev/null 2>&1 || true
}

set_theme() {
  local f
  for f in "${icon_targets[@]}"; do
    mkdir -p "$(dirname "$f")"
    printf '"%s"\n' "$THEME" > "$f"
  done
  printf '%s\n' "$THEME" > "$OVERRIDE"
  printf 'true\n' > "$CFG/com.system76.CosmicTk/v1/show_minimize"
  printf 'true\n' > "$CFG/com.system76.CosmicTk/v1/show_maximize"
  mkdir -p "$(dirname "$DECORATION")"
  printf 'ClientSide\n' > "$DECORATION"
  gsettings set org.gnome.desktop.interface icon-theme "$THEME" 2>/dev/null || true
}

apply_firefox() {
  local profile f backup line
  : > "$FIREFOX_LIST"
  for profile in "$HOME"/.mozilla/firefox/*.default*; do
    [ -d "$profile" ] || continue
    mkdir -p "$profile/chrome"
    f="$profile/chrome/userChrome.css"
    backup=""
    if [ -f "$f" ] && ! grep -qF "$START" "$f"; then
      backup="$(cat "$STATE_DIR/window-controls.last-backup" 2>/dev/null)/firefox-$(basename "$profile")-userChrome.css"
      cp "$f" "$backup"
    fi
    printf '%s|%s\n' "$f" "$backup" >> "$FIREFOX_LIST"
    cat > "$f" <<EOF
$START
/* Dream OS: thin window controls and red close on hover.
   Firefox must have toolkit.legacyUserProfileCustomizations.stylesheets=true. */
@namespace url(http://www.mozilla.org/keymaster/gatekeeper/there.is.only.xul);

.titlebar-buttonbox toolbarbutton,
.titlebar-buttonbox .toolbarbutton-icon {
  -moz-appearance: none !important;
  min-width: 16px !important;
  min-height: 16px !important;
  width: 16px !important;
  height: 16px !important;
  padding: 0 !important;
  margin: 0 !important;
  list-style-image: none !important;
}
.titlebar-min,
.titlebar-min .toolbarbutton-icon {
  list-style-image: url("file://$SRC/scalable/actions/window-minimize-symbolic.svg") !important;
}
.titlebar-max,
.titlebar-max .toolbarbutton-icon,
.titlebar-restore,
.titlebar-restore .toolbarbutton-icon {
  list-style-image: url("file://$SRC/scalable/actions/window-maximize-symbolic.svg") !important;
}
.titlebar-close,
.titlebar-close .toolbarbutton-icon {
  list-style-image: url("file://$SRC/scalable/actions/window-close-symbolic.svg") !important;
}
.titlebar-close:hover,
.titlebar-close:hover .toolbarbutton-icon {
  list-style-image: url("file://$SRC/window-close-hover.svg") !important;
}
EOF
    line="applied"
    [ -n "$backup" ] && line="applied, previous userChrome backed up"
    say "window-controls: Firefox $profile $line"
  done
}

apply_all() {
  [ -d "$SRC/scalable/actions" ] || { echo "window-controls: missing $SRC" >&2; exit 1; }
  backup_live
  [ -f "$STATE" ] || write_state
  install_theme
  set_theme
  bash "$REPO/scripts/gtk-radius.sh" install-watch --quiet
  apply_firefox
  say "window-controls: $THEME active, thin 16px glyphs, close red on hover"
  say "window-controls: log out and in once if an open app still uses its old controls"
}

revert() {
  [ -f "$STATE" ] || { echo "window-controls: no state file, nothing to revert" >&2; exit 1; }
  local f value
  # shellcheck disable=SC1090
  . "$STATE"
  for f in "${icon_targets[@]}"; do
    [ -f "$f" ] || continue
    printf '"%s"\n' "$PREV_OVERRIDE" > "$f"
  done
  printf '%s\n' "$PREV_OVERRIDE" > "$OVERRIDE"
  gsettings set org.gnome.desktop.interface icon-theme "$PREV_OVERRIDE" 2>/dev/null || true
  local key_file key_value
  for pair in \
    "show_minimize|${PREV_SHOW_MINIMIZE:-unset}" \
    "show_maximize|${PREV_SHOW_MAXIMIZE:-unset}"; do
    key_file="$CFG/com.system76.CosmicTk/v1/${pair%%|*}"
    key_value="${pair#*|}"
    if [ "$key_value" = unset ] || [ -z "$key_value" ]; then
      rm -f "$key_file"
    else
      printf '%s\n' "$key_value" > "$key_file"
    fi
  done
  if [ "${PREV_DECORATION:-unset}" = unset ] || [ -z "${PREV_DECORATION:-}" ]; then
    rm -f "$DECORATION"
  else
    printf '%s\n' "$PREV_DECORATION" > "$DECORATION"
  fi
  if [ "${CREATED_THEME:-0}" = 1 ]; then
    rm -rf "$DEST"
  fi
  bash "$REPO/scripts/gtk-radius.sh" controls-off --quiet
  if [ -f "$FIREFOX_LIST" ]; then
    while IFS='|' read -r f backup; do
      [ -n "${f:-}" ] || continue
      if [ -n "${backup:-}" ] && [ -f "$backup" ]; then
        mv "$backup" "$f"
      else
        rm -f "$f"
      fi
    done < "$FIREFOX_LIST"
  fi
  rm -f "$STATE" "$FIREFOX_LIST" "$STATE_DIR/window-controls.last-backup"
  gtk-update-icon-cache -f -t "$HOME/.local/share/icons/Cosmic-Monochrome-Dark" >/dev/null 2>&1 || true
  say "window-controls: reverted icon theme to $PREV_OVERRIDE"
}

cmd="apply"
for arg in "$@"; do
  case "$arg" in
    --quiet|-q) QUIET=1 ;;
    apply|revert) cmd="$arg" ;;
    *) echo "window-controls: unknown argument: $arg" >&2; exit 2 ;;
  esac
done

case "$cmd" in
  apply) apply_all ;;
  revert) revert ;;
esac
