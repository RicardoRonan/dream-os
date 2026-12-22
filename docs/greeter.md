# Cutefish-style lock and login screens

Dream OS patches `cosmic-greeter` so the lock screen and the login greeter use
the approved Cutefish-style **B** composition:

- date and large clock at the top center;
- avatar, display name, and password pill in a centered auth stack;
- now-playing card above the bottom controls (lock screen only);
- session and power controls in the bottom corners;
- full-screen wallpaper with an adaptive dark scrim.

The patch is `patches/cosmic-greeter-cutefish.patch`. It changes the layout
(`src/locker.rs`, `src/greeter.rs`, `src/cutefish.rs`) and carries the lock
screen fixes below; PAM, fingerprint, password fallback, keyring unlock, greetd
IPC, session-lock protocol handling, on-screen keyboard, accessibility, and
multi-monitor locking are untouched.

Install it with `just lock-screen` (or `dream lock-screen build` and
`sudo dream lock-screen install`), and remove it with `just lock-screen-off`
(or `sudo dream lock-screen revert`).

## Lock screen fixes

The patch also fixes a way the lock screen could stop accepting both
fingerprint and password until a restart (COSMIC 1.12.0):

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

## Use the CLI

```bash
dream lock-screen build      # resolve the installed commit, patch, build
dream lock-screen status     # installed source, marker, backup
sudo dream lock-screen install   # back up + install atomically
sudo dream lock-screen revert   # restore the stock binary
```

`build` resolves the source commit from the installed `cosmic-greeter` package
and fails if the patch does not apply. `install` requires root, backs up
`/usr/bin/cosmic-greeter` to `/usr/bin/cosmic-greeter.dream-os.bak`, stages the
new binary, and renames it into place. It never restarts the display manager.

The running desktop session keeps its `cosmic-greeter` lock client in memory,
so replacing `/usr/bin/cosmic-greeter` does not change the lock screen until
that process restarts. After installing, log out and back in, or restart the
session process (cosmic-session restarts it automatically):

```bash
pkill -TERM -u "$USER" -x cosmic-greeter
```

The login screen applies after logout or reboot. The media card exists only on
the lock screen because the login greeter has no user session bus.

## Build dependencies

`dream lock-screen build` runs `cargo build --release --locked` in
`~/.cache/dream-os/cosmic-greeter`. That build needs the greeter's native
development headers. On this COSMIC 1.12 host the tested set is:

```bash
sudo apt install \
  libxkbcommon-dev libwayland-dev wayland-protocols libdbus-1-dev \
  libfontconfig-dev libfreetype-dev libexpat1-dev libglib2.0-dev \
  libpam0g-dev libseat-dev libdisplay-info-dev libegl-dev libgles-dev \
  libudev-dev libgbm-dev libdrm-dev libinput-dev libdav1d-dev \
  libclang-dev
```

The installed `cosmic-greeter` is 1.12.0 at commit `d01786a`; the registry
entry is tested against that version. A COSMIC upgrade changes the commit and
makes `build` fail closed until the patch is rebased.

## Install and rollback

```bash
dream lock-screen build
sudo dream lock-screen install
```

If the lock or login screen is broken, switch to a TTY (`Ctrl+Alt+F3`), log in,
and restore the backup:

```bash
sudo install -m 755 /usr/bin/cosmic-greeter.dream-os.bak /usr/bin/cosmic-greeter
# or, if the backup is missing or not stock:
sudo apt install --reinstall cosmic-greeter
```

`dream lock-screen revert` restores the same backup and removes the Dream OS
marker, but leaves the display manager running.

## Scrim and media notes

- Wallpaper samples are decoded off the UI thread. Dark wallpapers get a
  lighter veil; light wallpapers get a stronger one so white text stays
  readable.
- If sampling fails, that output uses a fixed dark veil.
- The lock-screen media card discovers `org.mpris.MediaPlayer2.*` players,
  prefers a playing player, then a paused one, and hides itself when no player
  has metadata.
- Album art is cached until the art path changes. Previous/play-pause/next are
  shown only when the player advertises the capability.
- Media failures never delay authentication.

## Shell script

`scripts/greeter-center.sh {build|install|rollback}` (what `just lock-screen` and
`just lock-screen-off` run) builds the same Cutefish patch without the Rust
control plane. It is pinned to COSMIC 1.12.0 (`d01786a`): `build` and `install`
stop unless the installed `cosmic-greeter` package matches `VERSION`, and
`rollback` refuses to restore a 1.12 backup after apt has installed a newer
greeter. After a COSMIC upgrade, rebase the patch and update `COMMIT` and
`VERSION` in the script; `dream lock-screen` resolves the commit itself.

## Caveats

- COSMIC updates replace `/usr/bin/cosmic-greeter`. Rebuild and reinstall after
  upgrading.
- The running session keeps its lock screen in memory. After installing, log
  out and back in before testing the lock screen.
