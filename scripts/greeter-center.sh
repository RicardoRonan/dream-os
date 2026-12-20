#!/usr/bin/env bash
# Dream OS - build / install / rollback the centered-login greeter patch.
#   scripts/greeter-center.sh build     # compile (user-space, long)
#   scripts/greeter-center.sh install   # back up + install (needs sudo)
#   scripts/greeter-center.sh rollback  # restore the original binary (needs sudo)
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD="$HOME/.cache/dream-os/build/cosmic-greeter"
COMMIT="98df07d"           # must match the packaged cosmic-greeter version
PATCH="$REPO/patches/cosmic-greeter-center-login.patch"
BAK="/usr/bin/cosmic-greeter.dream-os.bak"

# True when dpkg says the installed greeter differs from the packaged one.
greeter_modified() {
  local report
  report="$(dpkg -V cosmic-greeter 2>/dev/null || true)"
  [[ "$report" == *"/usr/bin/cosmic-greeter"* ]]
}

cmd="${1:-}"

case "$cmd" in
  build)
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
    echo "Installed. Log out to test. If it fails, run: $0 rollback"
    echo "(From a TTY: Ctrl+Alt+F3, log in, then: sudo install -m 755 $BAK /usr/bin/cosmic-greeter)"
    ;;
  rollback)
    [ -f "$BAK" ] || { echo "No backup at $BAK"; exit 1; }
    # install replaces the file; cp fails with "Text file busy" while it runs.
    sudo install -m 755 "$BAK" /usr/bin/cosmic-greeter
    echo "Restored the greeter from $BAK."
    echo "If it still looks patched: sudo apt install --reinstall cosmic-greeter"
    ;;
  *)
    echo "usage: $0 {build|install|rollback}"; exit 1 ;;
esac
