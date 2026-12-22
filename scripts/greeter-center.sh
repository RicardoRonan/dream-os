#!/usr/bin/env bash
# Dream OS - build / install / rollback the patched greeter: the Cutefish-style
# login and lock screens, plus lock screen fixes so a stale prompt cannot leave
# the lock screen ignoring both fingerprint and password.
# `dream lock-screen` builds the same patch from the Rust control plane.
#   scripts/greeter-center.sh build     # compile (user-space, long)
#   scripts/greeter-center.sh install   # back up + install (needs sudo)
#   scripts/greeter-center.sh rollback  # restore the original binary (needs sudo)
#
# The same binary draws the lock screen, so a build from another COSMIC release
# would replace the lock screen with an older or newer one. build and install
# stop unless the packaged cosmic-greeter matches VERSION.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD="$HOME/.cache/dream-os/build/cosmic-greeter"
COMMIT="d01786a53f82e1f1ad1fa9ca1634f0a4906fd84c"   # tag epoch-1.12.0
VERSION="1.12.0"
PATCH="$REPO/patches/cosmic-greeter-cutefish.patch"
BAK="/usr/bin/cosmic-greeter.dream-os.bak"

check_version() {
  command -v dpkg-query >/dev/null 2>&1 || return 0
  local installed
  installed="$(dpkg-query -W -f='${Version}' cosmic-greeter 2>/dev/null || true)"
  installed="${installed#*:}"   # drop a Debian epoch
  case "$installed" in
    "") ;;
    "$VERSION"|"$VERSION"[!0-9]*) ;;
    *) echo "cosmic-greeter is $installed; the patch is pinned to $VERSION." >&2
       echo "Installing it would put a $VERSION lock screen on a $installed desktop." >&2
       echo "Update COMMIT and VERSION in $0 to the installed release first." >&2
       exit 1 ;;
  esac
}

# True when dpkg says the installed greeter differs from the packaged one.
greeter_modified() {
  local report
  report="$(dpkg -V cosmic-greeter 2>/dev/null || true)"
  [[ "$report" == *"/usr/bin/cosmic-greeter"* ]]
}

cmd="${1:-}"

case "$cmd" in
  build)
    check_version
    export PATH="$HOME/.cargo/bin:$PATH"
    command -v cargo >/dev/null 2>&1 || { echo "Install rustup first (see docs/greeter.md)"; exit 1; }
    mkdir -p "$(dirname "$BUILD")"
    [ -d "$BUILD" ] || git clone https://github.com/pop-os/cosmic-greeter "$BUILD"
    cd "$BUILD"
    git fetch --quiet origin
    git checkout --quiet --force "$COMMIT"   # also drops a previously applied patch
    git apply "$PATCH" || { echo "Patch does not apply to $COMMIT; not building." >&2; exit 1; }
    cargo build --release --locked
    echo "Built: $BUILD/target/release/cosmic-greeter"
    ;;
  install)
    BIN="$BUILD/target/release/cosmic-greeter"
    [ -x "$BIN" ] || { echo "No build at $BIN - run: $0 build"; exit 1; }
    check_version
    # Only ever back up the stock binary. Reinstalling over a patched greeter
    # must not replace the backup with the patched one.
    if command -v dpkg-query >/dev/null 2>&1 && dpkg-query -W cosmic-greeter >/dev/null 2>&1; then
      if greeter_modified; then
        [ -f "$BAK" ] || { echo "The installed greeter is not stock and there is no backup." >&2
          echo "Run first: sudo apt install --reinstall cosmic-greeter" >&2; exit 1; }
        echo "Greeter already patched; keeping the existing backup $BAK"
      else
        echo "Backing up /usr/bin/cosmic-greeter -> $BAK"
        sudo cp /usr/bin/cosmic-greeter "$BAK"
      fi
    elif [ ! -f "$BAK" ]; then
      echo "Backing up /usr/bin/cosmic-greeter -> $BAK"
      sudo cp /usr/bin/cosmic-greeter "$BAK"
    fi
    sudo install -m 755 "$BIN" /usr/bin/cosmic-greeter
    echo "Installed. The running session keeps the old lock screen in memory;"
    echo "log out and back in to test both. If it fails, run: $0 rollback"
    echo "(From a TTY: Ctrl+Alt+F3, log in, then: sudo install -m 755 $BAK /usr/bin/cosmic-greeter)"
    ;;
  rollback)
    [ -f "$BAK" ] || { echo "No backup at $BAK"; exit 1; }
    # An apt upgrade replaces the patched binary with stock. Restoring the
    # older backup then would put a $VERSION lock screen on a newer desktop.
    if command -v dpkg-query >/dev/null 2>&1; then
      installed="$(dpkg-query -W -f='${Version}' cosmic-greeter 2>/dev/null || true)"
      installed="${installed#*:}"
      case "$installed" in
        ""|"$VERSION"|"$VERSION"[!0-9]*) ;;
        *) echo "cosmic-greeter $installed is installed; the backup is from $VERSION." >&2
           echo "apt already restored the stock greeter. Not restoring; remove the old backup with:" >&2
           echo "  sudo rm $BAK" >&2
           exit 1 ;;
      esac
    fi
    # install replaces the file; cp fails with "Text file busy" while it runs.
    sudo install -m 755 "$BAK" /usr/bin/cosmic-greeter
    echo "Restored the greeter from $BAK."
    echo "If it still looks patched: sudo apt install --reinstall cosmic-greeter"
    ;;
  *)
    echo "usage: $0 {build|install|rollback}"; exit 1 ;;
esac
