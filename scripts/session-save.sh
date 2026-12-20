#!/usr/bin/env bash
# Dream OS - snapshot the currently running GUI apps to ~/.config/dream-os/session-apps
# Heuristic: match running processes against .desktop Exec entries.
# Takes one process snapshot and does all matching in a single awk run, so the
# periodic timer stays cheap however many apps are installed.
set -uo pipefail

OUT="$HOME/.config/dream-os/session-apps"
mkdir -p "$(dirname "$OUT")"

SKIP='^(cosmic-|gnome-|gjs|gdbus|xdg-|at-spi|pulseaudio|pipewire|wireplumber|dbus|systemd|gvfs|gnome-keyring|polkit|xdg-desktop-portal|im-launch|nm-applet|nvidia|orca|malcontent|tracker|ibus|fcitx|xembedsniproxy|kdeconnectd|kded)'
# Wrappers say nothing about which app is running, so they never count as one.
WRAPPERS='^(sh|bash|dash|python[0-9.]*|perl|pkexec|sudo|gtk-launch|gio)$'

files=()
for d in /usr/share/applications "$HOME/.local/share/applications" \
         /var/lib/flatpak/exports/share/applications \
         "$HOME/.local/share/flatpak/exports/share/applications"; do
  for f in "$d"/*.desktop; do
    [ -r "$f" ] && files+=("$f")
  done
done
[ "${#files[@]}" -gt 0 ] || { echo "No desktop entries found; nothing saved."; exit 0; }

tmp="$(mktemp "$OUT.XXXXXX")" || exit 1
trap 'rm -f "$tmp"' EXIT

uid="$(id -u)"
{
  ps -ww -u "$uid" -o comm= | sed 's/^/c\t/'
  ps -ww -u "$uid" -o args= | sed 's/^/a\t/'
  if command -v flatpak >/dev/null 2>&1; then
    flatpak ps --columns=application 2>/dev/null | sed 's/^/a\t/'
  fi
} | awk -v skip="$SKIP" -v wrappers="$WRAPPERS" '
  function finish(   cmd, n, i, part, base, app) {
    if (file == "" || hidden || !is_app || cmdline == "") return
    cmd = cmdline
    gsub(/%[a-zA-Z]/, "", cmd)
    sub(/^[ \t]+/, "", cmd)
    if (substr(cmd, 1, 1) == "\"") {
      # quoted program path, possibly with spaces
      cmd = substr(cmd, 2)
      i = index(cmd, "\"")
      base = i ? substr(cmd, 1, i - 1) : cmd
      n = 0
    } else {
      n = split(cmd, part, /[ \t]+/)
      i = 1
      if (part[1] ~ /(^|\/)env$/) {
        i = 2
        while (i <= n && (part[i] ~ /=/ || part[i] ~ /^-/)) i++
      }
      base = part[i]
    }
    sub(/^.*\//, "", base)
    if (base == "") return

    if (base == "flatpak") {
      app = ""
      for (i++; i <= n; i++)
        if (part[i] != "run" && part[i] !~ /^-/) { app = part[i]; break }
      if (app != "" && index(args, app)) print id
      return
    }
    if (base ~ skip || base ~ wrappers) return
    # the kernel truncates process names to 15 characters
    if (substr(base, 1, 15) in running) print id
  }

  FILENAME == "-" {
    if (substr($0, 1, 1) == "c") running[substr($0, 3)] = 1
    else args = args "\n" substr($0, 3)
    next
  }
  FNR == 1 {
    finish()
    file = FILENAME; id = file
    sub(/^.*\//, "", id); sub(/\.desktop$/, "", id)
    hidden = 0; is_app = 0; cmdline = ""; main = 0
  }
  /^\[/ { main = ($0 ~ /^\[Desktop Entry\]/); next }
  !main { next }
  tolower($0) ~ /^(nodisplay|hidden)=true/ { hidden = 1 }
  /^Type=Application/ { is_app = 1 }
  /^Exec=/ && cmdline == "" { cmdline = substr($0, 6) }
  END { finish() }
' - "${files[@]}" | sort -u > "$tmp"

if [ ! -s "$tmp" ]; then
  # Login, logout or a failed match: never replace a good list with nothing.
  [ -f "$OUT" ] || : > "$OUT"
  echo "No known apps running; kept $OUT"
  exit 0
fi
mv -f "$tmp" "$OUT"
echo "Saved $(wc -l < "$OUT") running app(s) to $OUT"
