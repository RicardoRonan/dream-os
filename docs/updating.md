# Installing and updating

Run everything from the repo folder, as your normal user. Only commands that
start with `sudo` need root. `just` on its own lists every recipe.

## Install just

Every command here runs through `just`. A fresh Pop!_OS install does not have
it. Check with `just --version`; if it is missing:

```bash
sudo apt install -y just
```

If apt has no `just` package (Pop!_OS 22.04 and older), install it for your
user. Open a new terminal afterwards, or add `~/.local/bin` to your `PATH`:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://just.systems/install.sh | bash -s -- --to ~/.local/bin
```

`sudo bash install/00-system-apt.sh` installs `just` as well, so on a new
install you can run that first and then use `just` straight away.

## New install

```bash
sudo apt install -y git just         # if they are missing
git clone https://github.com/RicardoRonan/dream-os
cd dream-os
sudo bash install/00-system-apt.sh   # system packages, once
just install                         # all user-space phases
```

Log out and back in, then run `just doctor`.

Without `just`, the same steps run directly:

| Instead of | Run |
|---|---|
| `just install` | `bash bootstrap.sh` |
| `just update` | `git pull --ff-only && bash scripts/update.sh` |
| `just doctor` | `bash scripts/doctor.sh` |
| `just window-controls` | `bash scripts/window-controls.sh apply` |
| `just lock-screen` | `bash scripts/greeter-center.sh build && bash scripts/greeter-center.sh install` |

## Update an existing install

Several parts run from copies outside the repo, so `git pull` alone does not
update them. The first time, pull by hand to get the new recipe:

```bash
git pull
just update
```

After that, `just update` does both. It refreshes the services you already have
(appearance sync, GTK overrides, Bluetooth audio, session restore, mouse, DS4)
and does not touch your panel layout, shortcuts or colours. The exception is
the lock screen: lock keys that still call the removed swaylock script are
switched to the stock COSMIC lock screen (the old file is kept as
`custom.bak.<timestamp>`), and an old bottom-left lock hot corner is removed.
Log out and back in, then run `just doctor`.

To re-apply everything instead, run `just install`. That resets the panel, dock
and custom shortcuts to the Dream OS defaults and switches to dark mode. The
previous panel, dock and shortcut files are saved beside the originals as
`*.bak.<timestamp>`.

## Steps `just update` does not do

Run only the ones that apply to you.

| If you... | Run |
|---|---|
| want Print / `Super+Shift+S` to annotate, and CosmicShot is missing | `sudo apt install -y wl-clipboard`, then `just cosmicshot` and `just shortcuts` (rewrites custom shortcuts, keeps a backup) |
| need Alt+Left/Alt+Right from the mouse side buttons | `just mouse-chords` (off: `just mouse-chords-off`) |
| use an Intel AX201 adapter and hear Bluetooth dropouts | `just bt-autosuspend` (this recipe now works; off: `just bt-autosuspend-off`) |
| use the Sway session | `just rice` (installs the new launcher that finds the right GPU) |
| applied boot tuning earlier | nothing; `just boot-tune-revert` now works with the saved state you already have |
| installed the patched greeter twice with the old script | your backup may be the patched copy; restore stock with `sudo apt install --reinstall cosmic-greeter` |
| installed the centered greeter before it targeted COSMIC 1.12 | your lock screen may be a 1.10 build; run `bash scripts/greeter-center.sh rollback`, or rebuild with `bash scripts/greeter-center.sh build` then `install`, and log out and back in |

## Optional features

| Feature | Install | Remove |
|---|---|---|
| macOS profile (WhiteSur icons, sizes, fonts) | `just macos` | `just macos-revert` |
| Thin window controls, red close on hover (on by default since `just install` applies them) | `just window-controls` | `just window-controls-revert` |
| Active app name in the panel (needs Rust) | `just active-window` | remove it in Settings -> Desktop -> Panel |
| Launcher and App Library open animation (needs Rust) | `just panel-open-animation` | `just panel-open-animation-off` |
| Invisible dock handle (needs Rust) | `just panel-handle` | `just panel-handle-off` |
| Wider window corner grab (needs Rust) | `just compositor-corners` | `just compositor-corners-off` |
| DualShock 4 battery tray | `just ds4` | `just ds4-off` |
| DS4 tray icon size, 1 to 10 | `just ds4-diameter 7` | `just ds4-diameter` (default) |
| DS4 as an Xbox 360 pad (`sudo apt install -y xboxdrv`) | `just ds4-xboxdrv` | `just ds4-xboxdrv-off` |
| Faster boot | `just boot-tune` | `just boot-tune-revert` |
| Sway or niri session | `just rice` | log in to COSMIC instead |

The patched binaries are pinned to one COSMIC version and are not rebuilt by
`just update`. After a COSMIC package update, remove them with the recipe in the
last column, or rerun the install recipe; it stops if the version no longer
matches.

## Undo and uninstall

- `just macos-revert` restores the last backup and turns the automatic sync off,
  so the old values stay. `just macos` turns it back on.
- `just uninstall` removes Dream OS user files, including the patched binaries.
  Backups stay in `~/.config/dream-os/backups`.
