#!/usr/bin/env bash
# Install CosmicShot for the current user, without sudo.
# It captures through cosmic-screenshot, then opens the shot in its editor.
set -euo pipefail

REPO_URL="${COSMICSHOT_URL:-https://github.com/attid/CosmicShot.git}"
BIN="$HOME/.local/bin/cosmicshot"
PKG_DIR="$HOME/.local/share/cosmicshot/cosmicshot"
LIB_DIR="$HOME/.local/lib/cosmicshot"
TYPE_DIR="$HOME/.local/share/girepository-1.0"
AUTOSTART="$HOME/.config/autostart/cosmicshot-tray.desktop"
ENABLE_TRAY="${COSMICSHOT_TRAY:-0}"

for cmd in git apt dpkg-deb python3 cosmic-screenshot wl-copy; do
  command -v "$cmd" >/dev/null 2>&1 || { echo "missing command: $cmd" >&2; exit 1; }
done

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

if [ -n "${COSMICSHOT_SRC:-}" ]; then
  SRC="$COSMICSHOT_SRC"
else
  git clone --depth 1 "$REPO_URL" "$WORK/src" >/dev/null
  SRC="$WORK/src"
fi

# User-space copy of gtk-layer-shell and the PyGObject cairo binding.
# cosmic-comp exposes layer shell only to unsandboxed clients, so the Flatpak
# build is not suitable here. python3-gi-cairo is often missing on a minimal
# COSMIC install; without it the annotation canvas fails with
# "Couldn't find foreign struct converter for 'cairo.Context'".
mkdir -p "$WORK/debs" "$WORK/root" "$LIB_DIR/gi" "$TYPE_DIR"
(
  cd "$WORK/debs"
  apt download gir1.2-gtklayershell-0.1 libgtk-layer-shell0 python3-gi-cairo >/dev/null 2>&1
  for deb in ./*.deb; do dpkg-deb -x "$deb" "$WORK/root"; done
)
TYPELIB="$(find "$WORK/root" -name GtkLayerShell-0.1.typelib -print -quit)"
LIBRARY="$(find "$WORK/root" -name 'libgtk-layer-shell.so.0.*' -type f -print -quit)"
CAIRO="$(find "$WORK/root" -name '_gi_cairo*.so' -type f -print -quit)"
[ -n "$TYPELIB" ] || { echo "GtkLayerShell typelib not found" >&2; exit 1; }
[ -n "$LIBRARY" ] || { echo "libgtk-layer-shell not found" >&2; exit 1; }
[ -n "$CAIRO" ] || { echo "PyGObject cairo binding not found" >&2; exit 1; }
install -m 0644 "$TYPELIB" "$TYPE_DIR/GtkLayerShell-0.1.typelib"
install -m 0644 "$LIBRARY" "$LIB_DIR/libgtk-layer-shell.so.0.8.2"
ln -sfn libgtk-layer-shell.so.0.8.2 "$LIB_DIR/libgtk-layer-shell.so.0"
install -m 0644 "$CAIRO" "$LIB_DIR/gi/$(basename "$CAIRO")"

cat > "$LIB_DIR/sitecustomize.py" <<EOF
# Make the user-space PyGObject cairo binding visible to the system gi package.
try:
    import gi
    path = "$LIB_DIR/gi"
    if path not in gi.__path__:
        gi.__path__.append(path)
except Exception:
    pass
EOF

export GI_TYPELIB_PATH="$TYPE_DIR${GI_TYPELIB_PATH:+:$GI_TYPELIB_PATH}"
export LD_LIBRARY_PATH="$LIB_DIR${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export PYTHONPATH="$LIB_DIR${PYTHONPATH:+:$PYTHONPATH}"
bash "$SRC/install.sh"

# The upstream launcher omits the user-space typelib/library/cairo paths.
cat > "$BIN" <<EOF
#!/usr/bin/env bash
set -euo pipefail
export PYTHONPATH="$LIB_DIR:$HOME/.local/share/cosmicshot\${PYTHONPATH:+:\$PYTHONPATH}"
export GI_TYPELIB_PATH="$TYPE_DIR\${GI_TYPELIB_PATH:+:\$GI_TYPELIB_PATH}"
export LD_LIBRARY_PATH="$LIB_DIR\${LD_LIBRARY_PATH:+:\$LD_LIBRARY_PATH}"
export GST_PLUGIN_PATH="$HOME/.local/lib/gstreamer-1.0\${GST_PLUGIN_PATH:+:\$GST_PLUGIN_PATH}"
exec /usr/bin/python3 -m cosmicshot "\$@"
EOF
chmod +x "$BIN"

if [ -f "$AUTOSTART" ]; then
  enabled=false
  [ "$ENABLE_TRAY" = 1 ] && enabled=true
  sed -i "s/^X-GNOME-Autostart-enabled=.*/X-GNOME-Autostart-enabled=$enabled/" "$AUTOSTART"
fi

"$BIN" --version
echo "CosmicShot installed; tray autostart is $ENABLE_TRAY."
