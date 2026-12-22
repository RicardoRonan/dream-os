#!/usr/bin/env bash
# Dream OS - refresh the installed copies of scripts and services after a pull.
#
# Several parts run from copies in ~/.local and ~/.config/systemd/user, so a
# "git pull" alone does not update them. This refreshes only what is already
# installed and leaves the panel layout, shortcuts and colours alone. The one
# shortcut change: lock keys that still point at the removed swaylock script
# are switched to the stock COSMIC lock screen.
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

# The Rust control plane, when installed with `just install-binary`.
if [ -x "$HOME/.local/bin/dream" ]; then
  if command -v cargo >/dev/null 2>&1 || [ -x "$HOME/.cargo/bin/cargo" ]; then
    run "dream control plane" env PATH="$HOME/.cargo/bin:$PATH" \
      cargo install --path "$ROOT/crates/dream-cli" --root "$HOME/.local" --locked
  else
    say "Skipping the dream binary: cargo is not installed"
  fi
fi

# Older installs bound Super+L, Super+Escape and Super+Ctrl+Q to
# ~/.local/bin/lock (swaylock-fprintd), which Dream OS no longer ships or
# supports. Point only those bindings at the stock COSMIC lock screen.
SHORTCUTS="$HOME/.config/cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom"
fix_lock_keys() {
  cp -a "$SHORTCUTS" "$SHORTCUTS.bak.$(date +%Y%m%d-%H%M%S)" &&
  sed -i -e 's|Spawn("[^"]*/\.local/bin/lock")|System(LockScreen)|g' \
         -e 's|Lock Screen (swaylock-fprintd)|Lock Screen|g' "$SHORTCUTS"
}
if grep -qs '/\.local/bin/lock")' "$SHORTCUTS"; then
  run "lock keys (stock COSMIC lock screen)" fix_lock_keys
fi
# The bottom-left lock hot corner re-locked right after unlocking.
if grep -qs '^\[lock\]' "$HOME/.config/waycorner/config.toml"; then
  run "hot corners (remove the lock corner)" bash "$ROOT/install/06-hotcorners.sh"
fi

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
if [ -f "$HOME/.local/share/dream-os/window-controls.state" ]; then
  run "window buttons" bash "$ROOT/scripts/window-controls.sh" apply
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
