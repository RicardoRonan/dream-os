#!/usr/bin/env bash
# Dream OS - refresh the installed copies of scripts and services after a pull.
#
# Several parts run from copies in ~/.local and ~/.config/systemd/user, so a
# "git pull" alone does not update them. This refreshes only what is already
# installed and leaves the panel layout, shortcuts and colours alone.
# Run it through: just update
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
UNITS="$HOME/.config/systemd/user"
fail=0

say() { printf '%s\n' "$*"; }
run() { # run <label> <command...>
  local label="$1"; shift
  say ""
  say "== $label"
  "$@" || { say "WARN: $label failed" >&2; fail=1; }
}
enabled() { systemctl --user is-enabled "$1" >/dev/null 2>&1; }

if enabled dream-os-appearance.timer; then
  run "appearance sync, GTK and Bluetooth audio" bash "$ROOT/install/05-crossapp.sh"
else
  say "Skipping appearance sync: not enabled (turn it on with: just crossapp)"
  if enabled dream-os-gtk-radius.timer; then
    run "GTK overrides" bash "$ROOT/scripts/gtk-radius.sh" install-watch
  fi
  if enabled dream-os-bt-sbc-xq.service; then
    run "Bluetooth audio" bash "$ROOT/scripts/bt-sbc-xq.sh" install
  fi
fi
if [ -f "$UNITS/dream-os-session-save.timer" ]; then
  run "session restore" bash "$ROOT/install/08-session.sh"
fi
if [ -f "$UNITS/dream-os-mouse-buttons.service" ]; then
  run "mouse buttons" bash "$ROOT/scripts/mouse-buttons.sh"
fi
if [ -f "$UNITS/ds4-battery-tray.service" ]; then
  run "DS4 battery tray" bash "$ROOT/scripts/ds4-battery-tray.sh" install
fi
if [ -f "$UNITS/ds4-xboxdrv.service" ]; then
  run "DS4 Xbox pad bridge" bash "$ROOT/scripts/ds4-xboxdrv.sh" install
fi

say ""
if [ "$fail" = 0 ]; then
  say "Update finished. Log out and back in, then run: just doctor"
else
  say "Update finished with warnings (see above)." >&2
fi
say "New optional features and manual steps: docs/updating.md"
exit "$fail"
