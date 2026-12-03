#!/usr/bin/env bash
# Dream OS - Phase 4: features.
# Utility applets (flatpak), 3-finger gestures, panel placement.
# User-space only. Idempotent. Hot corners need a Rust build (see docs).
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CFG="$HOME/.config"
PANEL="$CFG/cosmic/com.system76.CosmicPanel.Panel/v1"

# ---- utility applets (flatpak, cosmic remote) ------------------------------
APPLETS=(
  dev.cappsy.CosmicExtAppletLogoMenu
  io.github.marcelogomes90.cosmic-ext-applet-status-hub
  io.github.DrakRosmann.CosmicExtAppletQuickSettings
  io.github.marcelogomes90.cosmic-ext-applet-clip-keep
  com.github.codevardhan.caffeine-applet
  io.github.cosmic_utils.sysinfo-applet
  dev.DBrox.CosmicPrivacyIndicator
  com.github.bgub.CosmicExtAppletPomodoro
)
if command -v flatpak >/dev/null 2>&1; then
  for app in "${APPLETS[@]}"; do
    if flatpak info --user "$app" >/dev/null 2>&1; then
      echo "applet present: $app"
    else
      echo "installing applet: $app"
      flatpak install -y --user cosmic "$app" >/dev/null 2>&1 || echo "WARN: failed $app" >&2
    fi
  done
fi

# ---- panel placement (single source of truth) ------------------------------
# Wing order and clock position live in scripts/appearance.sh so 03 and 04
# cannot drift apart.
bash "$REPO/scripts/appearance.sh" panel
echo "Panel: Logo Menu + Active Window left; Status Hub + Clip Keep + Quick Settings + clock right."

# ---- Logo Menu: avatar/power menu -----------------------------------------
# The applet is sandboxed, so its images and menu config live in its config dir.
LM="$CFG/cosmic/dev.cappsy.CosmicExtAppletLogoMenu"
if flatpak info --user dev.cappsy.CosmicExtAppletLogoMenu >/dev/null 2>&1; then
  mkdir -p "$LM/v1"
  if [ -f "/var/lib/AccountsService/icons/$USER" ] && command -v python3 >/dev/null 2>&1; then
    python3 - "/var/lib/AccountsService/icons/$USER" "$LM/avatar.svg" <<'PY'
import base64, sys
from pathlib import Path
src, dst = Path(sys.argv[1]), Path(sys.argv[2])
data = base64.b64encode(src.read_bytes()).decode()
dst.write_text(f'''<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">
  <defs><clipPath id="avatar"><circle cx="32" cy="32" r="32"/></clipPath></defs>
  <image clip-path="url(#avatar)" x="0" y="0" width="64" height="64" preserveAspectRatio="xMidYMid slice" href="data:image/png;base64,{data}"/>
</svg>
''')
PY
    printf '"%s"\n' "$LM/avatar.svg" > "$LM/v1/custom_logo_path"
    echo "Logo Menu set to the account avatar."
  else
    cp "$REPO/assets/icons/DreamOS/scalable/actions/dream-os-menu-symbolic.svg" \
       "$LM/dream-os-menu-symbolic.svg"
    printf '"%s"\n' "$LM/dream-os-menu-symbolic.svg" > "$LM/v1/custom_logo_path"
    echo "Logo Menu set to the hamburger fallback icon."
  fi
  printf '"Cosmic (Symbolic)"\n' > "$LM/v1/logo"
  echo "true" > "$LM/v1/custom_logo_active"
  if [ ! -f "$LM/v1/menu_items" ]; then
    cat > "$LM/v1/menu_items" <<'EOF'
(
    items: [
        (item_type: LaunchAction, label: Some("About This Computer"), command: Some("cosmic-settings about")),
        (item_type: LaunchAction, label: Some("System Settings"), command: Some("cosmic-settings")),
        (item_type: Divider, label: None, command: None),
        (item_type: PowerAction, label: Some("Suspend"), command: Some("Suspend")),
        (item_type: PowerAction, label: Some("Restart"), command: Some("Restart")),
        (item_type: PowerAction, label: Some("Shut Down"), command: Some("Shutdown")),
        (item_type: Divider, label: None, command: None),
        (item_type: PowerAction, label: Some("Lock Screen"), command: Some("Lock")),
        (item_type: PowerAction, label: Some("Log Out"), command: Some("Logout")),
    ],
)
EOF
  fi
  # kill stale applet instances so the avatar/menu load on panel restart
  for _p in $(pgrep -f cosmic-ext-applet-logomenu); do kill "$_p" 2>/dev/null || true; done
fi

# ---- Quick Settings: Cutefish-style control centre -------------------------
QS="$CFG/cosmic/io.github.DrakRosmann.CosmicExtAppletQuickSettings/v1"
if flatpak info --user io.github.DrakRosmann.CosmicExtAppletQuickSettings >/dev/null 2>&1; then
  mkdir -p "$QS"
  printf '["wifi", "bluetooth", "dark-mode", "do-not-disturb", "microphone"]\n' > "$QS/tiles"
  echo "true" > "$QS/show_battery_percentage"
  echo '"small"' > "$QS/bar_spacing"
  echo '"medium"' > "$QS/panel_icon_size"
  echo "true" > "$QS/hide_active_tiles"
  [ -f "$QS/hidden_panel_icons" ] || echo '[]' > "$QS/hidden_panel_icons"
  echo "Quick Settings configured (Cutefish-style tiles + battery percentage)."
fi

# ---- notifications daemon ownership ---------------------------------------
# mako (installed with the rice) is enabled as a user service and claims
# org.freedesktop.Notifications in every graphical session. On COSMIC that
# blocks cosmic-notifications, so the panel never gets the applet fd and the
# bell is missing. The Sway rice starts mako from its own config, so masking
# the user unit is safe.
if command -v systemctl >/dev/null 2>&1 && systemctl --user show-environment >/dev/null 2>&1; then
  if systemctl --user cat mako.service >/dev/null 2>&1; then
    systemctl --user mask --now mako.service >/dev/null 2>&1 \
      && echo "Notifications: masked mako.service (COSMIC owns org.freedesktop.Notifications)."
    # restart the daemon so it can bind the name now that mako is gone
    pkill -x cosmic-notifications 2>/dev/null || true
  fi
fi

# ---- 3-finger gestures (4-finger is native in COSMIC) ----------------------
mkdir -p "$CFG"
cat > "$CFG/libinput-gestures.conf" <<'EOF'
# Dream OS gestures. COSMIC handles 4-finger natively; these add 3-finger.
# Reload: libinput-gestures-setup restart
gesture swipe up 3 cosmic-workspaces
gesture swipe down 3 cosmic-workspaces
EOF
if command -v libinput-gestures-setup >/dev/null 2>&1; then
  libinput-gestures-setup autostart start >/dev/null 2>&1 || true
  if id -nG "$USER" | grep -qw input; then
    libinput-gestures-setup restart >/dev/null 2>&1 || true
    echo "libinput-gestures configured and (re)started."
  else
    echo "3-finger gestures need input group access:"
    echo "  sudo usermod -aG input $USER   # then log out and back in"
  fi
else
  echo "libinput-gestures not installed yet (sudo bash install/00-system-apt.sh)."
fi

# ---- mouse back/forward buttons --------------------------------------------
# User service relays BTN_SIDE/BTN_EXTRA unchanged. Alt+Left/Alt+Right
# injection is opt-in with DREAM_OS_MOUSE_INJECT_CHORDS=1.
# Needs the input group for /dev/input and /dev/uinput.
bash "$REPO/scripts/mouse-buttons.sh" || true

pkill -x cosmic-panel 2>/dev/null || true
echo "Phase 4 done. Hot corners: see docs/features.md (needs a Rust build)."
