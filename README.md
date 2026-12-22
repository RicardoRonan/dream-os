# Dream OS

A clean, monochrome COSMIC desktop theme with a single, user-swappable accent —
plus a **rice flavour** (Sway + Waybar, or niri + DankMaterialShell) for those who want to own the shell.

Pure grayscale base (true black `#000` / true white `#FFF`), hairline borders, one signal
color, and a curated set of OS-like features. User-space first: nothing touches the
bootloader, kernel, or drivers.

## Wallpapers

| Obsidian (dark) | Titan (light) |
|---|---|
| ![Dark](assets/wallpapers/dream-os-dark.png) | ![Light](assets/wallpapers/dream-os-light.png) |

## Two flavours

| Flavour | Stack | Runs on |
|---|---|---|
| **Theme** (default) | COSMIC desktop (RON theme + configs) | Pop!_OS / any distro with COSMIC |
| **Rice** (`rice/`) | Sway + Waybar on Pop!_OS, Debian, Ubuntu and openSUSE; niri + DankMaterialShell on Fedora and Arch | alongside COSMIC |

See [`rice/README.md`](rice/README.md) for the rice.

## Theme

- **Obsidian** (dark, `#000000`) and **Titan** (light, `#FFFFFF`), tuned as two independent
  faces rather than a naive inversion.
- Pure neutral grayscale (no color cast); the accent is the only chroma.
- Accent default **Signal blue `#4C8DFF`**; changed in Settings → Desktop → Appearance
  (curated palette + custom picker).
- **Concentric radius scale** 8 / 10 / 12 / 14 px, 12 px dock; Standard density;
  hairlines instead of shadows; **neutral-grey** active-window ring.
- **Cutefish-style shell**: avatar power menu, live active-window title, Quick
  Settings control centre with grouped notifications, Clip Keep, and a soft
  blurred login backdrop (separate from the desktop wallpaper). The greeter
  keeps COSMIC's own centered login card; only its backdrop, theme and avatar
  are themed, not replaced with Cutefish's compositor-drawn pod.
- Frosted glass on the dock, floating windows and maximized COSMIC apps (Low
  strength); system UI and applet popups stay unblurred.
- Fonts: **SF Pro Text** (UI, falls back to bundled **Inter**), **JetBrains Mono
  Nerd Font** or **SF Mono** (terminal).

## What it installs

| Phase | Script | Contents |
|-------|--------|----------|
| 00 system | `install/00-system-apt.sh` | Papirus icons + grey folders, libinput-gestures, kdeconnect, ydotool, wl-clipboard |
| Rust | `dream install <phase>` | Same phases, backed by the `dream` control plane (see `docs/rust.md`) |
| 01 theme | `install/01-theme.sh` | Obsidian/Titan seeds + `.ron` import, density |
| 02 identity | `install/02-identity.sh` | PNG wallpapers + blurred login backdrop, Vimix cursors, icons, bundled fonts |
| 03 desktop | `install/03-desktop.sh` | full-width top bar, clock right, 48px dock |
| 04 features | `install/04-features.sh` | avatar Logo Menu, Quick Settings, Clip Keep, applets, gestures, panel |
| 05 crossapp | `install/05-crossapp.sh` | GTK/Qt font + theme sync, Bluetooth SBC-XQ |
| 06 hotcorners | `install/06-hotcorners.sh` | waycorner hot corners |
| 07 shortcuts | `install/07-shortcuts.sh` | launcher, lock, window arrangement, CosmicShot screenshots |
| 08 session | `install/08-session.sh` | restore apps after login |
| 09 icons | `install/09-power-icons.sh` | DreamOS icon overrides |
| 10 uninstall | `install/10-uninstall.sh` | remove Dream OS user files |

The live app-name item is the optional **Active Window** applet:
`just active-window` builds it from source and re-applies the panel. It needs
Rust and the COSMIC build headers; the install script prints the apt line if
they are missing.

## Rust control plane

The new `dream` binary is the Rust replacement for the shell/Python tools. It
is user-space only, backs up before mutating, and refuses to apply an
incompatible COSMIC patch:

```bash
cargo build --release --workspace
cargo install --path crates/dream-cli --root "$HOME/.local" --locked
dream compat                  # COSMIC version + commit per component
dream doctor                  # read-only health report
dream install all             # theme through icons, no legacy scripts
dream appearance apply        # theme, panel, dock, GTK/Qt, icons, cursor
dream services install        # mouse, DS4, Bluetooth, dock, HDMI, sync timers
```

`dream --home <dir>` roots every path and child command at a staging home, and
`--dry-run` prints changes without writing. See [`docs/rust.md`](docs/rust.md).

> **COSMIC 1.12 note:** the optional patch scripts under `scripts/` are still
> pinned to 1.11.0. Use `dream patches status` and rebase before running them;
> the Rust patch registry resolves the installed commit and fails closed.

## Usage

Dream OS runs through [`just`](https://just.systems). A fresh Pop!_OS install
does not include it; check with `just --version`, and if it is missing:

```bash
sudo apt install -y just
```

On a release whose apt has no `just` package (Pop!_OS 22.04 and older), install
it for your user instead, and make sure `~/.local/bin` is on your `PATH`:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://just.systems/install.sh | bash -s -- --to ~/.local/bin
```

`install/00-system-apt.sh` also installs `just`, so step 1 below covers it too.
[docs/updating.md](docs/updating.md#new-install) lists the commands to use without `just`.

```bash
# 1. system packages (once, needs sudo; includes just)
sudo bash install/00-system-apt.sh

# 2. user-space phases
just install          # or: bash bootstrap.sh

# theme only / verify
just theme
just doctor

# rice flavour (Sway + Waybar on Pop!_OS; remove with just rice-remove)
just rice
```

## Installing updates and new features

```bash
git pull
just update    # refreshes what you already have installed
just doctor    # after logging out and back in
```

[docs/updating.md](docs/updating.md) lists every optional feature with its
install and remove command, and the few steps `just update` leaves to you.

## Keyboard shortcuts

`install/07-shortcuts.sh` installs these COSMIC bindings. Re-run it after edits.

### Session

| Shortcut | Action |
|---|---|
| `Super`, `Super+/`, `Super+Space` | Launcher |
| `Ctrl+Space` | Input source |
| `Super+L`, `Super+Escape`, `Super+Ctrl+Q` | Lock screen |
| `Super+Shift+Escape` | Log out |
| `Super+Alt+Escape` | Terminate app |
| `Super+Q`, `Alt+F4` | Close window |
| `Print`, `Super+Shift+S` | Screenshot and annotate with CosmicShot |
| `Super+Shift+Alt+R` | Record the screen with CosmicShot |

### Apps

| Shortcut | Action |
|---|---|
| `Super+A` | App Library |
| `Super+W`, `Ctrl+Up` | Workspace overview |
| `Super+B` | Browser |
| `Super+F` | Home folder |
| `Super+T` | Terminal |
| `Super+V` | Clipboard history |
| `Alt+Space` | Hex dictation toggle |

### Windows and workspaces

| Shortcut | Action |
|---|---|
| `Super+Arrows` | Focus window |
| `Super+Shift+Arrows` | Move window |
| `Super+1` to `Super+9` | Switch workspace |
| `Super+Shift+1` to `Super+Shift+9` | Move window to workspace |
| `Super+0` | Last workspace |
| `Super+Shift+0` | Move to last workspace |
| `Super+Ctrl+Left/Right` | Previous or next workspace |
| `Alt+Tab`, `Super+Tab` | Window switcher |
| `Alt+Shift+Tab`, `Super+Shift+Tab` | Previous window |
| `Super+M` | Maximize |
| `Super+F11` | Fullscreen |
| `Super+G` | Toggle floating |
| `Super+Y` | Toggle tiling |
| `Super+S` | Toggle stacking |
| `Super+O` | Toggle orientation |
| `Super+X` | Swap window |
| `Super+Shift+P` | Sticky window |
| `Super+R`, `Super+Shift+R` | Resize outward, inward |

### Media keys

| Shortcut | Action |
|---|---|
| `XF86AudioRaiseVolume`, `XF86AudioLowerVolume` | Volume |
| `XF86AudioMute`, `XF86AudioMicMute` | Mute |
| `XF86MonBrightnessUp`, `XF86MonBrightnessDown` | Brightness |
| `XF86AudioPlay`, `XF86AudioPrev`, `XF86AudioNext` | Playback |
| `XF86PowerOff` | Power menu |

On the ThinkPad P15 Gen 1, `Insert`, `Home`, and `End` run
`~/.local/bin/media-key` for play/pause, previous, and next.

## Screenshots

`Print` and `Super+Shift+S` open CosmicShot. Drag to select a region, then draw
arrows, circles, underlines, text, blur, or crop. `install/07-shortcuts.sh`
installs it when missing, and falls back to the stock screenshot tool if that
fails. Run `just cosmicshot` to
install or repair it. The panel tray stays disabled; set `COSMICSHOT_TRAY=1` to
enable it.

## Window controls

`just install`, the setup wizard's macOS step and `just window-controls` install
a derived `DreamOS-Monochrome` icon theme that inherits your previous icon theme
(normally DreamOS, with the WhiteSur app icons) and replaces only the
window-control glyphs. `just update` re-applies them, and `just identity` keeps
them. In light mode the glyphs and accent text switch to dark grey. Every control uses `− □ ×`, a 16×16 box, and 1.5px strokes. GTK 3/4 get
hover-red close rules that survive COSMIC rewriting `gtk.css`. Firefox gets a
titlebar override that replaces the glyph `background-image` and swaps in a red
close icon on hover, with light and dark variants. The apply step also requests
client-side decorations so those rules reach apps that would otherwise use
COSMIC server-side controls. It sets a neutral accent text override so focused
native COSMIC controls stay grey; selected text elsewhere follows that color.
Native COSMIC header buttons share one style, so close stays grey on hover
there. Apps with private titlebars need their own override.

Undo with `just window-controls-revert`.

## macOS profile

The macOS-structure profile is optional and reversible. It installs WhiteSur
icons (keeping the Vimix cursor), then applies one set of geometry, type and
toolkit values:

```bash
just macos          # install WhiteSur icons if needed + apply the profile
just appearance     # show the live values
just macos-revert   # restore the last live backup and stop the automatic sync
```

`scripts/appearance.sh` is the single source of truth. It writes the COSMIC
theme radii, CosmicTk, panel, dock, GTK 3/4, Qt 5/6, Flatpak and gsettings in one
pass. A systemd path unit watches COSMIC's dark/light mode and updates GTK, Qt
and ZapZap as soon as it changes. Firefox keeps its selected theme, and Discord
keeps its own Appearance setting; choose System or Sync with computer there for
automatic switching. The core Dream OS theme still works without it.

## Migrating to the theme

`just migrate` runs an interactive setup wizard that applies the Dream OS
theme on top of a stock COSMIC desktop (theme seeds, identity, panel + dock,
cross-app sync, WhiteSur icons + macOS structure, verify). Each step asks for
confirmation; `--yes` runs everything and `migrate-step N` runs one step:

```bash
just migrate          # full migration with prompts
just migrate-list     # list the steps
just migrate-step 3   # run only step 3 (desktop / panel + dock)
```

## Layout

```
bootstrap.sh         entrypoint
Cargo.toml           Rust workspace (dream-core, dream-cli, dream-services)
crates/              Rust control plane and services
patches/registry.toml version-aware patch registry
justfile             install / update / theme / migrate / macos / rice / uninstall / doctor / system / Rust
install/             phased installers
configs/cosmic/      Dream OS .ron theme exports (source of truth)
configs/icons/       COSMIC app ID -> WhiteSur icon map
scripts/             appearance, icon map, gtk radius, doctor, greeter
assets/              wallpapers, icons, bundled fonts (Inter)
rice/                Sway/Waybar and niri/DankMaterialShell flavour
screenshots/         README gallery
docs/                updating, design, features, fonts, perf, greeter, animations, rust
patches/             cosmic-greeter, launcher, and App Library patches (Pop)
CHANGELOG.md
```

## Notes

- **User-space first.** Backups land beside originals as `<name>.bak.<ts>`, and
  `just macos` keeps a snapshot of the pre-change appearance in
  `~/.config/dream-os/backups/`.
- Everything is idempotent; re-running is safe.
- Themes are authored by importing `configs/cosmic/*.ron` via `cosmic-settings appearance import`.
- `just uninstall` removes Dream OS user files (backups kept).

## Distro support

- **Theme:** requires COSMIC installed. The installer is currently apt/Pop-centric;
  a distro-agnostic version (apt/dnf/pacman/zypper) is planned.
- **Rice:** distro-agnostic — see `rice/`.

## Changelog

See [CHANGELOG.md](CHANGELOG.md).
