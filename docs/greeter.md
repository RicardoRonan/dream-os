# Cutefish-style lock and login screens

Dream OS patches `cosmic-greeter` so the lock screen and the login greeter use
the approved Cutefish-style **B** composition:

- date and large clock at the top center;
- avatar, display name, and password pill in a centered auth stack;
- now-playing card above the bottom controls (lock screen only);
- session and power controls in the bottom corners;
- full-screen wallpaper with an adaptive dark scrim.

The patch is `patches/cosmic-greeter-cutefish.patch`. It changes presentation
only (`src/locker.rs`, `src/greeter.rs`, `src/cutefish.rs`); PAM, fingerprint,
password fallback, keyring unlock, greetd IPC, session-lock protocol handling,
on-screen keyboard, accessibility, and multi-monitor locking are untouched.

## Use the CLI

```bash
dream lock-screen build      # resolve the installed commit, patch, build
dream lock-screen status     # installed source, marker, backup
sudo dream lock-screen install   # back up + install atomically
dream lock-screen revert     # restore the stock binary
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
sudo cp /usr/bin/cosmic-greeter.dream-os.bak /usr/bin/cosmic-greeter
sudo systemctl restart cosmic-greeter
```

`dream lock-screen revert` does the same copy and removes the Dream OS marker,
but leaves the display manager running.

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

## Legacy script

`scripts/greeter-center.sh` is the old 1.10-era manual path. Do not run it on a
1.12 system; use `dream lock-screen` instead.
