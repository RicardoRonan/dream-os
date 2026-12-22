# Centered login (greeter patch)

COSMIC's greeter (`cosmic-greeter`) draws a **fixed** layout: a centered
866px-wide panel containing a **row** of *clock + status + buttons* (left) and
the *login block* (right). The login therefore sits ~200px right of screen
center, and there is **no setting** to change it (the greeter config only stores
`users` and `last_user`).

Dream OS patches it to a **centered column**: clock/buttons on top, login below,
both centered, in a compact 420px panel. See
`patches/cosmic-greeter-center-login.patch`.

Install it with `just lock-screen` and remove it with `just lock-screen-off`.

## Lock screen fixes

The same binary draws the lock screen, and the patch also fixes a way it can
stop accepting both fingerprint and password until a restart (COSMIC 1.12.0):

1. After a password unlock the old password prompt, with what you typed, stayed
   in memory and showed again at the next lock until the fingerprint step began.
2. Pressing Enter in that stale field put the lock screen into "Authenticating"
   and disabled the field. The fingerprint step's messages never cleared that
   state, so it stayed stuck while the fingerprint attempt waited.
3. A submit that reached no PAM prompt, or one whose PAM attempt had just ended,
   left the field disabled for good (or panicked the submit task).

The patch clears the prompt on lock and unlock (the unlock part is upstream
commit `355fa90`, after 1.12.0) and re-enables the field when a submit cannot
reach PAM.

## If the lock screen stops responding

You do not need to reboot. Switch to a text console with `Ctrl+Alt+F3`, log in
as yourself, and run:

```bash
journalctl -b --since "-15min" --no-pager _COMM=cosmic-greeter + _SYSTEMD_UNIT=fprintd.service > ~/lock-screen.log
sudo systemctl restart fprintd       # a stuck fingerprint reader
pkill -u "$USER" -x cosmic-greeter   # a stuck lock screen
```

cosmic-session starts the lock screen again, still locked, with a fresh
fingerprint and password prompt. Return with `Ctrl+Alt+F1` (or `F2`).
`~/lock-screen.log` shows what went wrong.

## Build

```bash
# toolchain (user-space)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path
export PATH="$HOME/.cargo/bin:$PATH"

mkdir -p ~/.cache/dream-os/build && cd ~/.cache/dream-os/build
git clone https://github.com/pop-os/cosmic-greeter.git
cd cosmic-greeter
git checkout d01786a            # must match the packaged version (epoch-1.12.0)

# apply the patch
git apply /path/to/dream-os/patches/cosmic-greeter-center-login.patch

# build (long; pulls git deps)
cargo build --release --locked
# -> target/release/cosmic-greeter
```

Build deps that may be needed (root): `pkg-config libxkbcommon-dev libwayland-dev
libpam0g-dev libssl-dev libdbus-1-dev libudev-dev cmake`.

## Install (with rollback)

`scripts/greeter-center.sh {build|install|rollback}` does all of this and never
overwrites the stock backup with a patched binary. By hand:

```bash
sudo cp /usr/bin/cosmic-greeter /usr/bin/cosmic-greeter.dream-os.bak
sudo install -m 755 target/release/cosmic-greeter /usr/bin/cosmic-greeter
```

Then **log out to test**. If the greeter fails, switch to a TTY (Ctrl+Alt+F3),
log in, and restore:

```bash
sudo install -m 755 /usr/bin/cosmic-greeter.dream-os.bak /usr/bin/cosmic-greeter
# or, if the backup is missing or not stock:
sudo apt install --reinstall cosmic-greeter
```

## Caveats

- The same binary draws the **lock screen**. A build from another COSMIC
  release puts an older or newer lock screen on your desktop, so
  `greeter-center.sh build` and `install` stop unless the installed
  `cosmic-greeter` package matches `VERSION` in the script.
- The running session keeps its lock screen process in memory. After
  `install`, log out and back in before testing the lock screen.
- Overwritten by COSMIC updates. Re-apply after upgrading (re-pin `COMMIT` and
  `VERSION` in `scripts/greeter-center.sh` to the new release tag).
- The greeter also cannot be translucent yet (upstream TODO) — frosted glass may
  not show on the *greeter*, only on the lock screen / launcher / overview.
- Tracked per COSMIC version; the patch targets the `greeter.rs` view layout.
