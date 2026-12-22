#!/usr/bin/env bash
# Dream OS doctor - verify installed tooling and applied theme.
set -u

CFG="$HOME/.config/cosmic"
pass=0; fail=0
check() {
  local name="$1" cmd="$2"
  if eval "$cmd" >/dev/null 2>&1; then
    printf "  \033[32mOK\033[0m   %s\n" "$name"; pass=$((pass+1))
  else
    printf "  \033[31mMISS\033[0m %s\n" "$name"; fail=$((fail+1))
  fi
}

echo "Dream OS doctor"

echo "-- theme --"
check "cosmic-settings"     "command -v cosmic-settings"
check "dark theme applied"  "grep -q 'dream-os-dark' '$CFG/com.system76.CosmicTheme.Dark/v2/name'"
check "light theme applied" "grep -q 'dream-os-light' '$CFG/com.system76.CosmicTheme.Light/v2/name'"
check "dark bg is #000000"  "grep -q '#000000FF' '$CFG/com.system76.CosmicTheme.Dark/v2/background'"
check "light bg is #FFFFFF" "grep -q '#FFFFFFFF' '$CFG/com.system76.CosmicTheme.Light/v2/background'"

echo "-- fonts --"
check "UI font (SF Pro Text or Inter)" "fc-list | grep -qiE 'SF Pro Text|Inter'"
check "SF Mono"             "fc-list | grep -qi 'SF Mono'"
check "JetBrains Mono (fallback)" "fc-list | grep -qi 'JetBrainsMono'"

echo "-- identity --"
check "Papirus icons"       "test -d /usr/share/icons/Papirus"
check "cursor theme installed" "test -d $HOME/.local/share/icons/WhiteSur-cursors -o -d $HOME/.local/share/icons/Vimix-cursors"
check "icon theme is DreamOS or Monochrome" "gsettings get org.gnome.desktop.interface icon-theme | grep -qE 'DreamOS|Cosmic-Monochrome'"
check "DreamOS theme installed" "test -f $HOME/.local/share/icons/DreamOS/index.theme"
check "hicolor index complete" "! test -f $HOME/.local/share/icons/hicolor/index.theme || grep -q '^\[scalable/apps\]' $HOME/.local/share/icons/hicolor/index.theme"

echo "-- appearance --"
check "header Compact" "grep -q Compact '$CFG/com.system76.CosmicTk/v1/header_size'"
check "theme applied globally" "grep -q true '$CFG/com.system76.CosmicTk/v1/apply_theme_global'"
check "WhiteSur icons" "test -d $HOME/.local/share/icons/WhiteSur-grey-dark"
check "App Library uses stock grid" "test ! -L $HOME/.local/share/icons/DreamOS/scalable/apps/com.system76.CosmicAppLibrary.svg"
check "Vimix cursor"      "test -d $HOME/.local/share/icons/Vimix-cursors"
check "Xcursor theme link" "test -e $HOME/.icons/Vimix-cursors"
check "cursor drag/resize aliases" "test -e $HOME/.local/share/icons/Vimix-cursors/cursors/dnd-link && test -e $HOME/.local/share/icons/Vimix-cursors/cursors/ew-resize"
check "dock L / 12px" "grep -qx L '$CFG/com.system76.CosmicPanel.Dock/v1/size' && grep -Fqx 'Some(12)' '$CFG/com.system76.CosmicPanel.Dock/v1/border_radius_override'"
check "dock padding 8px" "grep -Fqx 'Some(8)' '$CFG/com.system76.CosmicPanel.Dock/v1/padding_override'"
check "dock always hides" "grep -qx Always '$CFG/com.system76.CosmicPanel.Dock/v1/autohide'"
check "dock reveal handle" "if test -x $HOME/.local/bin/cosmic-panel; then grep -q 'handle_size: 16' '$CFG/com.system76.CosmicPanel.Dock/v1/autohide_behavior'; else grep -q 'handle_size: 8' '$CFG/com.system76.CosmicPanel.Dock/v1/autohide_behavior'; fi"
check "dock overlays windows" "grep -qx false '$CFG/com.system76.CosmicPanel.Dock/v1/exclusive_zone'"
check "i915 CCS import workaround" "grep -qx 'INTEL_DEBUG=noccs' '$HOME/.config/environment.d/dream-os.conf' && flatpak override --user --show 2>/dev/null | grep -qx 'INTEL_DEBUG=noccs' && systemctl --user show-environment 2>/dev/null | grep -qx 'INTEL_DEBUG=noccs'"
check "floating windows clipped" "grep -q 'clip_floating_windows: true' '$CFG/com.system76.CosmicComp/v1/appearance_settings'"
check "panel full width / flush" "grep -qx true '$CFG/com.system76.CosmicPanel.Panel/v1/expand_to_edges' && grep -qx 0 '$CFG/com.system76.CosmicPanel.Panel/v1/margin'"
check "clock on the right" "grep -q CosmicAppletTime '$CFG/com.system76.CosmicPanel.Panel/v1/plugins_wings' && ! grep -q CosmicAppletTime '$CFG/com.system76.CosmicPanel.Panel/v1/plugins_center'"
check "tray uses Status Hub" "grep -q cosmic-ext-applet-status-hub '$CFG/com.system76.CosmicPanel.Panel/v1/plugins_wings'"
check "Status Hub installed" "test -f $HOME/.local/share/flatpak/exports/share/applications/io.github.marcelogomes90.cosmic-ext-applet-status-hub.desktop -o -f /var/lib/flatpak/exports/share/applications/io.github.marcelogomes90.cosmic-ext-applet-status-hub.desktop"
# Only after `just ds4`.
[ -f "$HOME/.config/systemd/user/ds4-battery-tray.service" ] && \
check "Status Hub reads DS4 icon cache" "flatpak override --user --show io.github.marcelogomes90.cosmic-ext-applet-status-hub 2>/dev/null | grep -q '$HOME/.cache/dream-os/ds4-tray'"
check "radius scale 8/10/12/14" "grep -q 'radius_xs: (8.0' '$CFG/com.system76.CosmicTheme.Dark/v2/corner_radii' && grep -q 'radius_l: (14.0' '$CFG/com.system76.CosmicTheme.Dark/v2/corner_radii'"
check "GTK radius block" "grep -q 'dream-os-radius' $HOME/.config/gtk-4.0/gtk.css"
check "GTK dialog buttons" "grep -q 'dream-os-buttons' $HOME/.config/gtk-4.0/gtk.css"
check "GTK window-control block" "grep -q 'dream-os-controls' $HOME/.config/gtk-4.0/gtk.css"
check "window-control icon theme" "test -f $HOME/.local/share/icons/DreamOS-Monochrome/index.theme"
check "restore icon alias" "test -f $HOME/.local/share/icons/DreamOS-Monochrome/scalable/actions/view-restore-symbolic.svg"
check "symbolic icon path" "test -f $HOME/.local/share/icons/DreamOS-Monochrome/actions/symbolic/window-close-symbolic.svg"
check "symbolic foreground stroke" "grep -q 'class=\"foreground-stroke\"' $HOME/.local/share/icons/DreamOS-Monochrome/scalable/actions/window-close-symbolic.svg"
check "Firefox titlebar glyphs" "grep -rq 'background-image: url.*window-close-symbolic.svg' $HOME/.config/mozilla/firefox/*/chrome/userChrome.css"
check "Firefox light glyphs" "test -f $HOME/.local/share/icons/DreamOS-Monochrome/scalable/actions/window-close-symbolic-light.svg"
check "min/max controls shown" "grep -qx true '$CFG/com.system76.CosmicTk/v1/show_minimize' && grep -qx true '$CFG/com.system76.CosmicTk/v1/show_maximize'"
check "client-side decorations" "grep -qx ClientSide '$CFG/com.system76.CosmicComp/v1/decoration_preference'"
check "button order" "gsettings get org.gnome.desktop.wm.preferences button-layout | grep -q ':minimize,maximize,close'"
check "GTK override timer" "systemctl --user is-enabled dream-os-appearance.timer || systemctl --user is-enabled dream-os-gtk-radius.timer"
check "appearance sync timer" "systemctl --user is-enabled dream-os-appearance.timer"
check "appearance mode watcher" "systemctl --user is-enabled dream-os-appearance.path"
check "GTK/Qt follows COSMIC mode" "bash $HOME/.local/share/dream-os/appearance.sh check-mode"
check "SBC-XQ service" "systemctl --user is-enabled dream-os-bt-sbc-xq.service"

echo "-- features --"
check "stock COSMIC lock screen" "grep -q 'System(LockScreen)' '$CFG/com.system76.CosmicSettings.Shortcuts/v1/custom' && ! grep -qE 'swaylock|/\.local/bin/lock\"' '$CFG/com.system76.CosmicSettings.Shortcuts/v1/custom'"
check "no lock hot corner" "! grep -qs '^\[lock\]' $HOME/.config/waycorner/config.toml"
check "Clip Keep installed" "flatpak info --user io.github.marcelogomes90.cosmic-ext-applet-clip-keep >/dev/null 2>&1"
check "Clip Keep bound"      "grep -q 'cosmic-ext-applet-clip-keep --toggle' '$CFG/com.system76.CosmicSettings.Shortcuts/v1/custom'"
check "Quick Settings installed" "test -f $HOME/.local/share/flatpak/exports/share/applications/io.github.DrakRosmann.CosmicExtAppletQuickSettings.desktop -o -f /var/lib/flatpak/exports/share/applications/io.github.DrakRosmann.CosmicExtAppletQuickSettings.desktop"
check "libinput-gestures"   "command -v libinput-gestures"
# Optional Rust builds: check them only once they have been installed.
[ -e "$HOME/.local/bin/cosmic-launcher" ] && \
check "launcher animation" "test -x $HOME/.local/bin/cosmic-launcher && test -f $HOME/.local/share/dream-os/launcher-animation"
[ -e "$HOME/.local/bin/cosmic-app-library" ] && \
check "App Library animation" "test -x $HOME/.local/bin/cosmic-app-library && test -f $HOME/.local/share/dream-os/app-library-animation"
if [ -f "$HOME/.config/systemd/user/dream-os-mouse-buttons.service" ]; then
  # Only present after "just mouse-chords"; native buttons need nothing.
  check "mouse chords service" "systemctl --user is-enabled dream-os-mouse-buttons.service"
  check "python3-evdev"       "python3 -c 'import evdev'"
fi
check "screenshot key"      "! grep -q cosmicshot '$CFG/com.system76.CosmicSettings.Shortcuts/v1/custom' || test -x $HOME/.local/bin/cosmicshot"
check "input group (mouse/gestures)" "id -nG $USER | grep -qw input"
check "kdeconnect"          "command -v kdeconnect-cli"
check "ydotool"             "command -v ydotool"

echo "-- notifications --"
check "cosmic-notifications owns Notifications" "busctl --user status org.freedesktop.Notifications 2>/dev/null | grep -q cosmic-notifications"
check "no mako conflict"    "! systemctl --user is-active mako.service 2>/dev/null"

echo
echo "$pass passed, $fail missing"
[ "$fail" -eq 0 ]
