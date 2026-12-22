#!/usr/bin/env bash
# Dream OS - uniform thin window controls across user-space apps.
#
# Installs a small derived icon theme that inherits the current Monochrome pack
# and overrides only the four window-control glyphs. Also sets a neutral accent
# text color for focused native COSMIC controls, adds a GTK CSS block for
# hover-red close, and applies a Firefox override when profiles exist.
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
ACCENT_TEXT_LIST="$STATE_DIR/window-controls.accent-text"

BASE="${WINDOW_CONTROLS_BASE:-Cosmic-Monochrome-Dark}"
THEME="${WINDOW_CONTROLS_THEME:-DreamOS-Monochrome}"
DEST="$HOME/.local/share/icons/$THEME"
ACCENT_TEXT="${WINDOW_CONTROLS_ACCENT_TEXT:-#BEBEBEFF}"
# Light mode needs a darker grey to stay readable on white.
ACCENT_TEXT_LIGHT="${WINDOW_CONTROLS_ACCENT_TEXT_LIGHT:-#5A5A5AFF}"
START='/* >>> dream-os-window-controls >>> */'
USERJS_START='// >>> dream-os-window-controls >>>'
USERJS_END='// <<< dream-os-window-controls <<<'
QUIET=0

say() { [ "$QUIET" = 1 ] || printf '%s\n' "$*"; }

icon_targets=(
  "$CFG/com.system76.CosmicTk/v1/icon_theme"
  "$CFG/com.system76.CosmicTheme.Dark/v2/icon_theme"
  "$CFG/com.system76.CosmicTheme.Light/v2/icon_theme"
  "$CFG/com.system76.CosmicTheme.Dark.Builder/v2/icon_theme"
  "$CFG/com.system76.CosmicTheme.Light.Builder/v2/icon_theme"
)

accent_text_targets=(
  "$CFG/com.system76.CosmicTheme.Dark/v2/accent_text"
  "$CFG/com.system76.CosmicTheme.Light/v2/accent_text"
)
accent_text_labels=(dark-v2 light-v2)

backup_live() {
  local ts dir
  ts="$(date +%Y%m%d-%H%M%S)"
  dir="$BACKUP_ROOT/window-controls-$ts"
  mkdir -p "$dir" "$STATE_DIR"
  cp "$HOME/.config/gtk-3.0/gtk.css" "$dir/gtk-3.0.css" 2>/dev/null || true
  cp "$HOME/.config/gtk-4.0/gtk.css" "$dir/gtk-4.0.css" 2>/dev/null || true
  cp "$OVERRIDE" "$dir/icon-theme.txt" 2>/dev/null || true
  cp "$DECORATION" "$dir/decoration_preference" 2>/dev/null || true
  cp "$CFG/com.system76.CosmicTk/v1/show_minimize" "$dir/show_minimize" 2>/dev/null || true
  cp "$CFG/com.system76.CosmicTk/v1/show_maximize" "$dir/show_maximize" 2>/dev/null || true
  cp "$STATE" "$dir/window-controls.state" 2>/dev/null || true
  local i
  for i in "${!accent_text_targets[@]}"; do
    cp "${accent_text_targets[$i]}" "$dir/accent-text-${accent_text_labels[$i]}" 2>/dev/null || true
  done
  say "window-controls: backup $dir"
  printf '%s\n' "$dir" > "$STATE_DIR/window-controls.last-backup"
}

write_accent_state() {
  local f value
  [ -f "$ACCENT_TEXT_LIST" ] && return
  : > "$ACCENT_TEXT_LIST"
  for f in "${accent_text_targets[@]}"; do
    if [ -f "$f" ]; then
      value="$(tr -d '\r\n' < "$f")"
      [ -n "$value" ] || value="None"
    else
      value="unset"
    fi
    printf '%s|%s\n' "$f" "$value" >> "$ACCENT_TEXT_LIST"
  done
}

set_accent_text() {
  local f
  write_accent_state
  for f in "${accent_text_targets[@]}"; do
    mkdir -p "$(dirname "$f")"
    case "$f" in
      *CosmicTheme.Light/*) printf 'Some("%s")\n' "$ACCENT_TEXT_LIGHT" > "$f" ;;
      *) printf 'Some("%s")\n' "$ACCENT_TEXT" > "$f" ;;
    esac
  done
}

write_state() {
  local prev_override prev_tk created prev_min prev_max prev_decoration
  [ -s "$OVERRIDE" ] && prev_override="$(tr -d '[:space:]' < "$OVERRIDE")" || prev_override="DreamOS"
  prev_tk="$(cat "$CFG/com.system76.CosmicTk/v1/icon_theme" 2>/dev/null | tr -d '[:space:]' || printf '%s' "$prev_override")"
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
  local parent=""
  # Inherit the icon theme that was active before (normally DreamOS, which
  # carries the WhiteSur app mappings), so only the window controls change.
  [ -f "$STATE" ] && parent="$(sed -n 's/^PREV_OVERRIDE=//p' "$STATE")"
  [ "$parent" = "$THEME" ] && parent=""
  mkdir -p "$DEST/scalable/actions" "$DEST/actions/symbolic"
  cat > "$DEST/index.theme" <<EOF
[Icon Theme]
Name=DreamOS Monochrome
Comment=Monochrome icons with uniform thin window controls
Inherits=${parent:+$parent,}$BASE,hicolor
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
  cp "$SRC/window-close-hover.svg" "$DEST/scalable/actions/"
  for icon in \
    window-minimize-symbolic.svg \
    window-maximize-symbolic.svg \
    window-restore-symbolic.svg \
    view-restore-symbolic.svg \
    window-close-symbolic.svg; do
    sed 's/#CCCCCC/#5A5A5A/g' "$SRC/scalable/actions/$icon" \
      > "$DEST/scalable/actions/${icon%.svg}-light.svg"
  done
  sed 's/#FF6B6B/#D93025/g' "$SRC/window-close-hover.svg" \
    > "$DEST/scalable/actions/window-close-hover-light.svg"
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

firefox_profiles() {
  local ini root dir line path relative
  {
    for ini in "$HOME/.config/mozilla/firefox/profiles.ini" "$HOME/.mozilla/firefox/profiles.ini"; do
      [ -f "$ini" ] || continue
      relative=1
      while IFS= read -r line; do
        case "$line" in
          IsRelative=*) relative="${line#*=}" ;;
          Path=*)
            path="${line#*=}"
            if [ "$relative" = 1 ]; then
              printf '%s\n' "$(dirname "$ini")/$path"
            else
              printf '%s\n' "$path"
            fi
            ;;
        esac
      done < "$ini"
    done
    for root in "$HOME/.config/mozilla/firefox" "$HOME/.mozilla/firefox"; do
      [ -d "$root" ] || continue
      for dir in "$root"/*.default*; do
        [ -d "$dir" ] && printf '%s\n' "$dir"
      done
    done
  } | awk '!seen[$0]++'
}

apply_firefox_userjs() {
  local f backup
  f="$1"
  backup="$(cat "$STATE_DIR/window-controls.last-backup" 2>/dev/null)/firefox-$(basename "$(dirname "$f")")-user.js"
  printf '%s|%s\n' "$f" "$backup" >> "$FIREFOX_LIST"
  if [ -f "$f" ] && grep -qF "$USERJS_START" "$f"; then
    return
  fi
  [ -f "$f" ] && cp "$f" "$backup"
  cat >> "$f" <<EOF
$USERJS_START
user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);
$USERJS_END
EOF
}

# Newest saved copy of a profile's own userChrome.css. Revert moves the copy
# back, so anything still here has not been restored yet.
saved_userchrome() {
  local f found=""
  for f in "$BACKUP_ROOT"/window-controls-*/"firefox-$1-userChrome.css"; do
    [ -f "$f" ] && found="$f"
  done
  printf '%s' "$found"
}

apply_firefox() {
  local profile f backup backup_root line
  : > "$FIREFOX_LIST"
  backup_root="$(cat "$STATE_DIR/window-controls.last-backup" 2>/dev/null)"
  while IFS= read -r profile; do
    [ -d "$profile" ] || continue
    mkdir -p "$profile/chrome"
    f="$profile/chrome/userChrome.css"
    backup=""
    if [ -f "$f" ] && ! grep -qF "$START" "$f"; then
      backup="$backup_root/firefox-$(basename "$profile")-userChrome.css"
      cp "$f" "$backup"
    elif [ -f "$f" ]; then
      # Already ours from an earlier apply: keep pointing at the user's file.
      backup="$(saved_userchrome "$(basename "$profile")")"
    fi
    printf '%s|%s\n' "$f" "$backup" >> "$FIREFOX_LIST"
    cat > "$f" <<EOF
$START
/* Dream OS: thin window controls and red close on hover.
   Firefox 162 draws titlebar glyphs as background images on
   .toolbarbutton-icon, so override that property, not list-style-image. */
@namespace url(http://www.mozilla.org/keymaster/gatekeeper/there.is.only.xul);

.titlebar-button > .toolbarbutton-icon {
  background-size: 16px 16px !important;
  background-position: center center !important;
  background-repeat: no-repeat !important;
}
.titlebar-min > .toolbarbutton-icon {
  background-image: url("file://$DEST/scalable/actions/window-minimize-symbolic.svg") !important;
}
.titlebar-max > .toolbarbutton-icon {
  background-image: url("file://$DEST/scalable/actions/window-maximize-symbolic.svg") !important;
}
.titlebar-restore > .toolbarbutton-icon {
  background-image: url("file://$DEST/scalable/actions/window-restore-symbolic.svg") !important;
}
.titlebar-close > .toolbarbutton-icon {
  background-image: url("file://$DEST/scalable/actions/window-close-symbolic.svg") !important;
}
.titlebar-button:not(:hover) > .toolbarbutton-icon {
  background-color: transparent !important;
}
.titlebar-button:hover > .toolbarbutton-icon {
  background-color: color-mix(in srgb, currentColor 15%, transparent) !important;
}
.titlebar-close:hover > .toolbarbutton-icon {
  background-image: url("file://$DEST/scalable/actions/window-close-hover.svg") !important;
  background-color: color-mix(in srgb, #FF6B6B 18%, transparent) !important;
}
@media (prefers-color-scheme: light) {
  .titlebar-min > .toolbarbutton-icon {
    background-image: url("file://$DEST/scalable/actions/window-minimize-symbolic-light.svg") !important;
  }
  .titlebar-max > .toolbarbutton-icon {
    background-image: url("file://$DEST/scalable/actions/window-maximize-symbolic-light.svg") !important;
  }
  .titlebar-restore > .toolbarbutton-icon {
    background-image: url("file://$DEST/scalable/actions/window-restore-symbolic-light.svg") !important;
  }
  .titlebar-close > .toolbarbutton-icon {
    background-image: url("file://$DEST/scalable/actions/window-close-symbolic-light.svg") !important;
  }
  .titlebar-close:hover > .toolbarbutton-icon {
    background-image: url("file://$DEST/scalable/actions/window-close-hover-light.svg") !important;
    background-color: color-mix(in srgb, #D93025 18%, transparent) !important;
  }
}
EOF
    apply_firefox_userjs "$profile/user.js"
    line="applied"
    [ -n "$backup" ] && line="applied, previous userChrome backed up"
    say "window-controls: Firefox $(basename "$profile") $line"
  done < <(firefox_profiles)
}


apply_all() {
  [ -d "$SRC/scalable/actions" ] || { echo "window-controls: missing $SRC" >&2; exit 1; }
  backup_live
  [ -f "$STATE" ] || write_state
  install_theme
  set_theme
  set_accent_text
  bash "$REPO/scripts/gtk-radius.sh" install-watch --quiet
  apply_firefox
  say "window-controls: $THEME active, thin 16px glyphs, close red on hover"
  say "window-controls: log out and in once if an open app still uses its old controls"
}

strip_userjs_block() {
  local f tmp
  f="$1"
  tmp="$f.dream-os.tmp"
  awk -v start="$USERJS_START" -v end="$USERJS_END" '
    $0 == start { skip = 1; next }
    skip && $0 == end { skip = 0; next }
    !skip { print }
  ' "$f" > "$tmp" && mv "$tmp" "$f"
}

revert() {
  [ -f "$STATE" ] || { echo "window-controls: no state file, nothing to revert" >&2; exit 1; }
  if [ "$(head -c1 "$STATE")" = "{" ]; then
    echo "window-controls: these were applied by the Rust tool; run: dream window-controls revert" >&2
    exit 1
  fi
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
  if [ -f "$ACCENT_TEXT_LIST" ]; then
    while IFS='|' read -r f value; do
      [ -n "${f:-}" ] || continue
      mkdir -p "$(dirname "$f")"
      if [ "${value:-unset}" = unset ] || [ -z "${value:-}" ]; then
        rm -f "$f"
      else
        printf '%s\n' "$value" > "$f"
      fi
    done < "$ACCENT_TEXT_LIST"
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
      elif [ -f "$f" ] && grep -qF "$USERJS_START" "$f"; then
        strip_userjs_block "$f"
        [ -s "$f" ] || rm -f "$f"
      else
        rm -f "$f"
      fi
    done < "$FIREFOX_LIST"
  fi
  rm -f "$STATE" "$ACCENT_TEXT_LIST" "$FIREFOX_LIST" "$STATE_DIR/window-controls.last-backup"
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
