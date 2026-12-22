#!/usr/bin/env bash
# Dream OS rice - install a Wayland rice + lay down Dream OS configs.
#   apt/zypper  -> Sway + Waybar (packaged on Debian/Ubuntu/openSUSE)
#   dnf/pacman  -> niri + DankMaterialShell (packaged on Fedora/Arch)
# Installing deps needs sudo; copying configs is user-space.
#
#   bash rice/install-rice.sh            # install + configure
#   bash rice/install-rice.sh configs    # only (re)copy configs
#   bash rice/install-rice.sh remove     # undo the session, masks and autostart edits
set -uo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RICE="$REPO/rice"
CFG="$HOME/.config"

say()  { printf '%s\n' "$*"; }
warn() { printf 'WARN: %s\n' "$*" >&2; }

detect_pm() {
  for pm in apt dnf pacman zypper; do
    command -v "$pm" >/dev/null 2>&1 && { echo "$pm"; return; }
  done
  echo none
}

preflight_login_screen() {
  # The rice adds a session; it NEVER touches the login screen.
  local link=/etc/systemd/system/display-manager.service
  if [ ! -e "$link" ] && [ ! -L "$link" ]; then
    warn "display-manager.service is missing - the login screen wouldn't start at boot."
    warn "Restore it FIRST:  sudo bash \"$REPO/scripts/restore-login-screen.sh\""
    warn "Aborting so we don't make things worse."
    exit 1
  fi
  say "Login screen OK ($(readlink -f "$link")) - the rice does NOT touch it."
}

# ---- stacks -----------------------------------------------------------------

install_sway() {
  local pm="$1"
  case "$pm" in
    apt)
      sudo apt-get update
      sudo apt-get install -y sway swaybg swayidle swaylock waybar wofi mako-notifier \
        grim slurp wl-clipboard cliphist mate-polkit kitty brightnessctl pavucontrol \
        blueman network-manager-gnome
      ;;
    zypper)
      sudo zypper install -y sway swaybg swayidle swaylock waybar wofi mako grim slurp \
        wl-clipboard cliphist polkit-gnome kitty brightnessctl pavucontrol \
        blueman NetworkManager-applet
      ;;
  esac
  backup_and_copy "$RICE/sway"  "$CFG/sway"
  backup_and_copy "$RICE/waybar" "$CFG/waybar"
  backup_and_copy "$RICE/mako"  "$CFG/mako"
  backup_and_copy "$RICE/wofi"  "$CFG/wofi"

  # Hybrid Intel+NVIDIA: use the non-NVIDIA card AND pass --unsupported-gpu, or sway aborts
  # with "Proprietary Nvidia drivers are NOT supported".
  # cosmic-greeter runs as its own user and only reads /usr/share/wayland-sessions,
  # so a ~/.local session file is ignored - write the system one (sudo).
  sudo install -Dm755 "$RICE/bin/dream-os-sway" /usr/local/bin/dream-os-sway
  sudo tee /usr/share/wayland-sessions/dream-os-sway.desktop >/dev/null <<'EOF'
[Desktop Entry]
Name=Sway (Dream OS)
Comment=Dream OS rice (hybrid NVIDIA aware)
Exec=/usr/local/bin/dream-os-sway
Type=Application
DesktopNames=sway
EOF
  # Also make the stock "Sway" entry work, including one patched by an older
  # version of this script.
  sudo sed -i -E 's#^Exec=(sway|env WLR_DRM_DEVICES=.* sway --unsupported-gpu)$#Exec=/usr/local/bin/dream-os-sway#' \
    /usr/share/wayland-sessions/sway.desktop 2>/dev/null || true

  # Stop the packaged user services from starting over COSMIC: waybar would
  # draw a second bar, and mako would steal org.freedesktop.Notifications from
  # cosmic-notifications (the panel bell then never appears). Sway starts both
  # from its own config.
  for unit in waybar.service mako.service; do
    systemctl --user mask --now "$unit" 2>/dev/null || true
  done

  # blueman-applet / nm-applet autostart in *every* session (incl. COSMIC), where
  # COSMIC already ships its own applets -> duplicated tray icons. Disable the
  # XDG autostart here; the Sway config execs them itself.
  mkdir -p "$HOME/.config/autostart"
  for a in blueman nm-applet; do
    if [ -e "/etc/xdg/autostart/$a.desktop" ]; then
      cat > "$HOME/.config/autostart/$a.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=$a (disabled by Dream OS rice)
Hidden=true
EOF
    fi
  done

  say "Sway + Waybar configured (session appears at login)."
}

install_niri() {
  local pm="$1"
  case "$pm" in
    dnf)
      sudo dnf copr enable -y avengemedia/dms || warn "copr enable failed"
      sudo dnf install -y niri dms matugen kitty
      ;;
    pacman)
      sudo pacman -Syu --needed niri dms-shell-niri matugen xwayland-satellite \
        xdg-desktop-portal-gnome xdg-desktop-portal-gtk kitty
      ;;
  esac
  backup_and_copy "$RICE/niri" "$CFG/niri"
  if command -v systemctl >/dev/null 2>&1 && command -v dms >/dev/null 2>&1; then
    systemctl --user add-wants niri.service dms 2>/dev/null || true
  fi
  say "niri + DankMaterialShell configured."
}

# The bar, launcher and notifications draw their icons with JetBrainsMono Nerd
# Font. No distro used here packages it everywhere, so install it user-space.
install_nerd_font() {
  if fc-list 2>/dev/null | grep -qi 'JetBrainsMono Nerd Font'; then
    say "JetBrainsMono Nerd Font already installed."
    return 0
  fi
  local dir="$HOME/.local/share/fonts/JetBrainsMonoNerd" tmp
  tmp="$(mktemp -d)"
  if curl -fsSL -o "$tmp/f.tar.xz" \
       https://github.com/ryanoasis/nerd-fonts/releases/latest/download/JetBrainsMono.tar.xz &&
     mkdir -p "$dir" && tar -xJf "$tmp/f.tar.xz" -C "$dir" --wildcards '*.ttf'; then
    fc-cache -f "$dir" >/dev/null 2>&1 || true
    say "Installed JetBrainsMono Nerd Font -> $dir"
  else
    warn "Could not install JetBrainsMono Nerd Font; bar icons will show as boxes."
  fi
  rm -rf "$tmp"
}

# Undo what install_sway did outside ~/.config/{sway,waybar,mako,wofi,niri}.
# Those config folders and the packages are left for you to remove.
remove_rice() {
  sudo rm -f /usr/local/bin/dream-os-sway /usr/share/wayland-sessions/dream-os-sway.desktop
  sudo sed -i 's#^Exec=/usr/local/bin/dream-os-sway$#Exec=sway#' \
    /usr/share/wayland-sessions/sway.desktop 2>/dev/null || true
  # mako stays masked: install/04-features.sh masks it so COSMIC keeps notifications.
  systemctl --user unmask waybar.service 2>/dev/null || true
  for a in blueman nm-applet; do
    f="$HOME/.config/autostart/$a.desktop"
    grep -qs 'disabled by Dream OS rice' "$f" && rm -f "$f"
  done
  # Undo `systemctl --user add-wants niri.service dms`.
  rm -f "$HOME/.config/systemd/user/niri.service.wants/dms.service"
  say "Rice session removed. Configs stay in ~/.config/{sway,waybar,mako,wofi,niri};"
  say "remove the packages with your package manager if you no longer want them."
}

backup_and_copy() {
  local src="$1" dst="$2"
  mkdir -p "$dst"
  for f in "$src"/*; do
    local base; base="$(basename "$f")"
    if [ -e "$dst/$base" ] && ! cmp -s "$f" "$dst/$base"; then
      cp -a "$dst/$base" "$dst/$base.bak.$(date +%Y%m%d-%H%M%S)"
    fi
    cp -a "$f" "$dst/$base"
  done
  say "Installed $(basename "$src") -> $dst"
}

# ---- run --------------------------------------------------------------------

pm="$(detect_pm)"
say "Detected package manager: $pm"
preflight_login_screen

case "$pm" in
  apt|zypper) stack=sway ;;
  dnf|pacman) stack=niri ;;
  *)          stack=sway ;;
esac

case "${1:-all}" in
  remove)
    remove_rice
    exit 0
    ;;
  configs)
    if [ "$stack" = sway ]; then
      backup_and_copy "$RICE/sway" "$CFG/sway"; backup_and_copy "$RICE/waybar" "$CFG/waybar"
      backup_and_copy "$RICE/mako" "$CFG/mako"; backup_and_copy "$RICE/wofi" "$CFG/wofi"
    else
      backup_and_copy "$RICE/niri" "$CFG/niri"
    fi
    ;;
  all)
    case "$stack" in
      sway) install_sway "$pm" ;;
      niri) install_niri "$pm" ;;
    esac
    install_nerd_font
    ;;
  *) echo "usage: $0 [all|configs|remove]"; exit 1 ;;
esac

cat <<EOF

Done. Next:
  1. Log out and pick the "$stack" session at the login screen to try the rice.
  2. Dream OS wallpaper/fonts come from the theme install (just identity).
  3. The rice never disables your login - COSMIC stays as the fallback session.
     If you ever drop to a TTY:  sudo bash "$REPO/scripts/restore-login-screen.sh"
EOF
