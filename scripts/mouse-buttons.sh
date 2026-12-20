#!/usr/bin/env bash
# Dream OS - optional Alt+Left/Alt+Right mapping for the mouse side buttons.
#
# Apps handle Back/Forward natively, so nothing runs by default. Set
# DREAM_OS_MOUSE_INJECT_CHORDS=1 to install a service that injects the key
# chords for apps that ignore the native buttons, and =0 to turn it off again.
# Without the variable, an earlier choice is kept.
#
# The service reads /dev/input and writes /dev/uinput, which needs the input
# group: sudo usermod -aG input "$USER"
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="$HOME/.local/bin/dream-os-mouse-buttons"
UNIT="$HOME/.config/systemd/user/dream-os-mouse-buttons.service"

saved() { # value of an Environment= line in the installed unit
  [ -f "$UNIT" ] || return 0
  sed -n "s/^Environment=\"\{0,1\}$1=\([^\"]*\)\"\{0,1\}$/\1/p" "$UNIT" | head -n 1
}
chords="${DREAM_OS_MOUSE_INJECT_CHORDS:-$(saved DREAM_OS_MOUSE_INJECT_CHORDS)}"
mouse_name="${DREAM_OS_MOUSE_NAME:-$(saved DREAM_OS_MOUSE_NAME)}"

have_session=0
if command -v systemctl >/dev/null 2>&1 && systemctl --user show-environment >/dev/null 2>&1; then
  have_session=1
fi

if [ "$chords" != 1 ]; then
  if [ "$have_session" = 1 ]; then
    systemctl --user disable --now dream-os-mouse-buttons.service 2>/dev/null || true
  fi
  rm -f "$UNIT" "$BIN"
  [ "$have_session" = 0 ] || systemctl --user daemon-reload
  echo "Mouse buttons: native Back/Forward, no background service."
  echo "  For apps that ignore them: just mouse-chords"
  exit 0
fi

mkdir -p "$HOME/.local/bin" "$(dirname "$UNIT")"
cp -f "$REPO/scripts/mouse-buttons.py" "$BIN"
chmod +x "$BIN"

{
  cat <<EOF
[Unit]
Description=Dream OS - mouse back/forward buttons

[Service]
Type=simple
Environment=PYTHONUNBUFFERED=1
Environment=DREAM_OS_MOUSE_INJECT_CHORDS=1
EOF
  [ -z "$mouse_name" ] || printf 'Environment="DREAM_OS_MOUSE_NAME=%s"\n' "$mouse_name"
  cat <<EOF
ExecStart=$BIN
Restart=on-failure
RestartSec=3

[Install]
WantedBy=default.target
EOF
} > "$UNIT"

if [ "$have_session" = 1 ]; then
  systemctl --user daemon-reload
  systemctl --user enable dream-os-mouse-buttons.service >/dev/null 2>&1 || true
  if id -nG | grep -qw input; then
    systemctl --user restart dream-os-mouse-buttons.service
    echo "Mouse buttons: service started (side buttons send Alt+Left/Alt+Right)."
  else
    echo "Mouse buttons: service installed, but it needs input group access."
    echo "  sudo usermod -aG input $(id -un)"
    echo "Then log out and back in. The service starts automatically."
  fi
else
  echo "Mouse buttons: service installed; no user systemd session to enable it."
fi
