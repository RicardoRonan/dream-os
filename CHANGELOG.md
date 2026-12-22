# Changelog

All notable changes to Dream OS are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **Dialog buttons**: GTK 3/4 and libadwaita confirmation buttons now match
  COSMIC's dialogs: accent-filled pill for the primary action, red pill for
  destructive actions, neutral pill for cancel and other choices. They follow
  the accent and light/dark mode. Applied with the GTK overrides by
  `just install`, `just macos`, `just crossapp` and `just update`.
- **Cutefish-style lock and login screens**: `patches/cosmic-greeter-cutefish.patch`
  gives both a centered clock, avatar and password pill over a full-screen
  wallpaper with an adaptive scrim, power and session controls in the bottom
  corners, and a now-playing card on the lock screen. Build and install with
  `just lock-screen` or `dream lock-screen`; it replaces the centered-login
  patch and carries the lock screen fixes.
- **Rust control plane (`dream`)**: a new workspace (`dream-core`, `dream-cli`,
  `dream-services`) replaces the custom Bash/Python logic with typed config
  rendering, atomic writes, manifest backups/reverts, dynamic COSMIC version
  discovery, RON preservation, and a temporary-home test suite. Services now
  include the mouse relay, DS4 tray, SBC-XQ watcher, dock aliases, session
  persistence, MPRIS media keys, and HDMI resume.
- **Version-aware patch registry** (`patches/registry.toml`): resolves the
  installed COSMIC commit, stages builds atomically, and fails before replacing
  a running binary when a patch does not apply. The old scripts remain as a
  fallback while the patch set is rebased.
- **Rust install phases**: `dream install theme|identity|desktop|features|
  crossapp|hotcorners|shortcuts|session|icons|all`, with `--dry-run` and a
  generated install manifest for `dream uninstall`.
- **`docs/rust.md`** and CI (fmt, clippy, tests, release build).
- **macOS-structure profile**: `scripts/appearance.sh` applies one set of
  geometry, type, icon and cursor values to COSMIC, CosmicTk, the panel, the
  dock, GTK 3/4, Flatpak and gsettings. Apply with `just macos`, revert with
  `just macos-revert`.
- WhiteSur icon theme via `scripts/install-whitesur.sh`, with
  `configs/icons/cosmic-app-map.tsv` mapping COSMIC app IDs to squircle icons.
  The cursor stays Vimix.
- **Rice flavour** scaffold (`rice/`): Sway + Waybar on apt/zypper systems, niri +
  DankMaterialShell (+ Matugen) on dnf/pacman, running alongside COSMIC. The
  login screen is not changed. See `rice/`.
- Bundled fallback font (Inter) under `assets/fonts/`, installed to `~/.local/share/fonts`.
- **Update command**: `just update` pulls and refreshes the installed copies of
  scripts and services. `docs/updating.md` covers installs, updates and every
  optional feature.
- **Mouse back/forward chords (optional)**: `just mouse-chords` installs a user
  service that maps `BTN_SIDE`/`BTN_BACK` to Alt+Left and
  `BTN_EXTRA`/`BTN_FORWARD` to Alt+Right. Needs the `input` group.
- `just ds4-xboxdrv-off`, and a size argument for `just ds4-diameter`.
- **Bluetooth SBC-XQ**: `scripts/bt-sbc-xq.sh` installs a user service that
  selects `a2dp-sink-sbc_xq` on any BlueZ card that offers it, at login and on
  reconnect. Standard SBC remains available for manual selection.
- **Status Hub tray**: the panel uses
  `io.github.marcelogomes90.cosmic-ext-applet-status-hub` on both displays
  instead of the stock status area, clearing duplicate grey placeholder icons
  left by the COSMIC 1.11 tray bug. Falls back to the stock applet when Status
  Hub is not installed.
- **Cutefish-inspired shell**: the panel now puts the account avatar and a live
  Active Window title on the left; Clip Keep and Quick Settings (control centre,
  grouped notifications, privacy indicators, battery percentage) sit with the
  Status Hub and clock on the right. `just active-window` builds the optional
  title applet; `install/04-features.sh` installs and configures the rest.
- **Login backdrop**: `assets/wallpapers/dream-os-login.png` is a soft-blurred,
  darkened copy of the Obsidian wallpaper. `install/02-identity.sh` writes it to
  the greeter's wallpaper state, separate from the desktop's per-mode
  background, so the login screen is minimal without softening the desktop.
- **PNG wallpapers**: the shipped wallpapers are now 3840×2160 PNGs, because
  COSMIC's background decoder does not support SVG. The SVGs remain as source.
- **Invisible dock handle (optional)**: `patches/cosmic-panel-invisible-handle.patch`
  and `scripts/panel-handle.sh` build a local cosmic-panel that keeps the
  auto-hide strip transparent. `just panel-handle` installs it and raises the
  hover target to 16px; `just panel-handle-off` restores the stock panel and the
  8px visible handle. The strip still blocks pointer input over its height.
- **Wider corner resize (optional)**: `patches/cosmic-comp-corner-grab.patch`
  and `scripts/compositor-corner-grab.sh` build a local cosmic-comp with 28px
  corner zones while keeping the 10px edge band. `just compositor-corners`
  installs it for the next login; `just compositor-corners-off` removes it.
- **Subtle panel open animations**: patched launcher and App Library binaries add
  a 200ms ease-out fade and upward slide. The launcher keeps its 140ms Alt+Tab
  settle. Dismiss stays immediate: layer-shell unmap cannot fade without
  holding keyboard and pointer input. Install both with
  `just panel-open-animation`; see `docs/animations.md`.
- **Uniform window controls**: `just window-controls` installs a derived
  `DreamOS-Monochrome` theme with 16×16, 1.5px stroked `− □ ×` glyphs, matching
  GTK and Firefox overrides, a `view-restore-symbolic` alias, a red close
  button on hover, and `decoration_preference: ClientSide` so apps draw their own
  controls. `just window-controls-revert` restores the previous values.

### Changed
- The Rust appearance path merges unknown panel applets and user shortcuts
  instead of replacing the whole list, and discovers COSMIC config/profiles by
  version instead of hardcoding `v1`/`v2`.
- The DS4 tray is now a pure-Rust StatusNotifierItem using `ksni`/`zbus`; it
  removes the GTK3, PyGObject, AppIndicator, and GSettings schema dependencies.
- The mouse relay is a pure-Rust `evdev` service; `python3-evdev` is no longer
  required by the Dream OS services.
- `dream services install` manages the mouse, DS4, SBC-XQ, dock, HDMI, and
  appearance/GTK sync units.
- Bare `just` lists the recipes instead of running the full install.
- The mouse relay no longer runs by default. It passed every motion event
  through Python only to send it on unchanged.
- One background timer instead of two: the appearance sync also keeps the GTK
  overrides in place.
- The session snapshot matches all desktop entries in one pass instead of
  starting several processes per entry.
- The DS4 tray finds the paired controller through BlueZ instead of a fixed
  address, and caches its rendered icons.
- The Sway session finds the non-NVIDIA card at login instead of assuming
  `card0`. `Super+Shift+C` reloads its config.
- Adopted Cutefish's 8/10/12/14 px radius scale (windows and menus 14,
  cards 12) in the COSMIC theme exports, installer seeds and GTK CSS.
- Documented launcher and App Library close as immediate. A 200ms fade-out
  would have to delay `destroy_layer_surface`, which keeps the launcher's
  exclusive keyboard grab and the App Library's fullscreen click target.
  Rollback is unchanged: `just panel-open-animation-off` removes only the
  local binaries and markers.
- Recorded the reduced-motion check. The portal `reduced-motion` key is
  missing, COSMIC Accessibility has no motion switch, and the patched
  binaries do not read GNOME `enable-animations`. No new setting was added.
- `Print` and `Super+Shift+S` now launch CosmicShot instead of the stock
  screenshot action. CosmicShot captures through `cosmic-screenshot`, then opens
  an editor for arrows, circles, highlighter, text, blur, and crop. Install or
  repair it with `just cosmicshot`; the panel tray stays disabled by default.
- Added `Super+Shift+P` for the sticky-window action (visible on all
  workspaces). This is separate from always-on-top, which COSMIC 1.11 does not
  expose.
- Frosted glass now covers floating and maximized COSMIC windows
  (`frosted_windows` and `frosted_maximized_apps`), not just the dock. GTK and
  Electron apps may stay opaque because they draw their own window background.
- Replaced "16 px everywhere" with a concentric radius scale (since tuned to
  8/10/12/14 px: 14 px windows, 12 px cards and dock).
  The top bar and tiled/maximized windows stay square.
- Panel: full width and flush, XS height, opaque, clock at the far right.
- Dock: 48 px icons (size L), 12 px radius (matches cards), 0.5 opacity, 8 px padding and
  spacing. The 4 px margin and 8 px reveal handle are kept for stacked displays.
- Header bars: `Compact`; interface density stays `Standard`. Monospace is now
  JetBrainsMono Nerd Font or SF Mono, not Ubuntu Mono.
- Enabled `apply_theme_global` so COSMIC colours, fonts and icons reach GTK,
  Qt, VS Code and Flatpak.
- `scripts/gtk-radius.sh` now installs a two-minute systemd timer instead of a
  path unit. The path unit watched the files its own service writes and could
  hit systemd's start limit.
- Cursor: kept **Vimix-cursors** instead of switching to WhiteSur. The macOS
  profile uses WhiteSur for icons only; `just macos` passes `--icons-only`.
- Documented the upstream multi-monitor dock reveal limitation
  (`pop-os/cosmic-panel#656`) in `docs/perf.md`.

### Fixed
- **CosmicShot**: the annotation canvas no longer fails with "Couldn't find
  foreign struct converter for 'cairo.Context'" on installs without
  `python3-gi-cairo`; `just cosmicshot` installs the binding user-space. The
  launcher also now separates `PYTHONPATH`, `GI_TYPELIB_PATH` and
  `LD_LIBRARY_PATH` entries with `:`, so an existing value no longer corrupts
  the path. Ported from the `feat/rust-rewrite` branch.
- **Window buttons**: `just install`, the setup wizard's macOS step and
  `just update` now apply the custom window controls; `just identity` and
  `09-power-icons` no longer reset the icon theme and hide them. The
  `DreamOS-Monochrome` theme inherits your previous icon theme (DreamOS and its
  WhiteSur app icons) instead of only `Cosmic-Monochrome-Dark`. In light mode
  the GTK glyphs and accent text use dark grey. The GTK block is written only
  while the controls are on, so `just window-controls-revert` sticks.
- **GTK 3**: maximized, tiled and fullscreen windows have square corners again.
- **Appearance**: `just macos-revert` restores the state from before the first
  `just macos`, not the previous Dream OS run. A fresh `just macos` no longer
  writes `gtk-icon-theme-name=Adwaita`.
- **Rice**: Super+Shift+L moves windows right again; lock is `Super+Escape`. The
  bar shows its icons and seconds, `just rice` installs JetBrainsMono Nerd Font
  and kitty for niri, the polkit agent starts on openSUSE, Sway loads the
  distro's `config.d` snippets, and `just rice-remove` undoes the session.
- `just migrate-step N` passes the step number; `just mako` no longer passes a
  flag `unmask` ignores.
- `just doctor` no longer fails on optional features you haven't installed or
  on a missing hicolor index.
- `just fix-login` repairs a dangling `display-manager.service` alias.
- `just lock-screen-off` refuses to put an old greeter on a newer COSMIC.
- `just compositor-corners` matches the short commit in the Debian version,
  and `panel-handle.sh` accepts versions with a Debian epoch.
- Mouse Forward sends Left Alt+Right, so it works where Right Alt is AltGr.
- DS4 Xbox bridge: the D-pad is mapped.
- **Rust window buttons**: `dream window-controls` and `dream install` now write
  the icon-theme override, so the appearance sync no longer swaps the custom
  buttons back to plain DreamOS. The button theme inherits the previous icon
  theme, light mode uses dark-grey glyphs, the GTK block is written only while
  the controls are on, and revert removes the state and restores the override.
- `dream lock-screen revert` stages and renames the backup instead of copying
  over the running greeter, which failed with "Text file busy".
- `just update` rebuilds the `dream` binary when it is installed.
- **Install**: `install/00-system-apt.sh` installs `just` and `git`, the README
  and `docs/updating.md` explain how to get `just` on a fresh Pop!_OS (apt, or
  its installer where apt has none) and list the commands to use without it,
  and `bootstrap.sh` warns when `just` is missing.
- **Lock screen**: the bottom-left hot corner no longer locks the session. It
  fired while reaching for the corner, and after unlocking the pointer was still
  there, so the screen locked again at once. Lock with `Super+L`.
- **Lock screen**: `just update` now points `Super+L`, `Super+Escape` and
  `Super+Ctrl+Q` at the stock COSMIC lock screen when they still call the
  removed `~/.local/bin/lock` swaylock script, and removes an old lock hot
  corner. `just doctor` checks both.
- **Lock screen**: it could stop accepting both fingerprint and password until a
  restart. A password prompt left over from the last unlock showed again at
  the next lock, and pressing Enter in it left the field disabled behind
  "Authenticating". The greeter patch now clears the prompt on lock and unlock
  (backporting upstream `355fa90`) and re-enables the field when a submit cannot
  reach PAM. Install with `just lock-screen`; `docs/greeter.md` explains how to
  recover from a stuck lock screen without rebooting.
- **Lock screen**: `scripts/greeter-center.sh` built the greeter, which also
  draws the lock screen, from COSMIC 1.10.0 and installed it whatever COSMIC
  version was present. It now targets 1.12.0 (`d01786a`) and stops when the
  installed `cosmic-greeter` package is a different version.
- `just uninstall` deleted the appearance backups, left timers enabled, kept the
  patched compositor, launcher and App Library, and left settings pointing at a
  deleted icon theme.
- `just boot-tune-revert` stopped with "unknown: command not found" when a
  service had been disabled before tuning. It also left the boot menu timeout
  in an EFI variable that overrides `loader.conf`.
- A login more than two minutes after boot could empty the saved session before
  it was restored. An empty snapshot no longer replaces the list.
- `just macos-revert` was undone by the sync timer within two minutes.
- Applying the window controls twice and then reverting deleted a custom Firefox
  `userChrome.css`.
- Reinstalling the patched greeter overwrote the stock backup, and a patch that
  did not apply was ignored.
- `gtk.css` gained two blank lines every two minutes.
- `just bt-autosuspend` never worked, as root or as a user.
- `install/02-identity.sh` stopped when COSMIC had no wallpaper state yet, and
  re-running it dropped the Qt and Intel GPU session settings.
- The Inter fallback was overwritten by SF Pro Text even when that font was
  missing, and used a family name the bundled font does not have.
- Print did nothing until CosmicShot was installed by hand.
- The SBC-XQ watcher stayed stopped after the audio server restarted.
- `ds4-xboxdrv.sh remove` killed itself, "Show Battery Details" crashed the DS4
  window, and a failed `just migrate-step` reported success.
- Added `.gitattributes` so Windows checkouts keep LF line endings.
- Window controls now resolve to the same thin glyphs in COSMIC, GTK and
  browsers. COSMIC symlinked both `gtk.css` files to one generated stylesheet,
  so shared CSS caused GTK3 parse errors and the GTK4 block overwrote GTK3.
  Each version now uses a wrapper that imports the generated stylesheet and
  carries its own block; icons are installed in both `scalable/actions` and
  `actions/symbolic`.
- Mouse back/forward buttons no longer navigate twice in browsers. The user
  service was observing the raw side-button event and injecting Alt+Left while
  the native button also reached the compositor. It now grabs the mouse and
  relays it through a virtual device, consuming only the mapped buttons.
- Cursor consistency: expose `Vimix-cursors` under `~/.icons` for Xcursor,
  XWayland and Qt, fill the missing drag and resize cursor names, export
  `XCURSOR_PATH`, and pass the same theme and size to Flatpak. Existing apps
  need a restart or relogin to drop a previously loaded cursor.
- COSMIC regenerated the resolved theme on login and reset its font/icon
  fields to Open Sans and `Cosmic`, which also reset gsettings. Added a
  two-minute `dream-os-appearance.timer` that restores the SF Pro Text,
  JetBrainsMono and DreamOS values only when they drift.
- Applications icon showed a gear because the COSMIC App Library was mapped
  to WhiteSur's `applications-system` gear. Removed that mapping and added
  stale-link cleanup, so the App Library uses its stock grid icon and Settings
  keeps the gear.
- Floating window borders had square or mismatched corners on Firefox and
  OpenCode because the compositor did not clip floating windows. Set
  `clip_floating_windows=true` so the window and its own border are clipped to
  the 12px theme radius. Tiled windows stay square.
- Maximized windows stopped short of the bottom edge because the hidden dock
  still reserved its height (`exclusive_zone=true`). The dock now overlays
  windows (`exclusive_zone=false`); only the top bar reserves space.
- Dock stayed visible when no window overlapped it and could cover window tabs.
  Dock autohide is now `Always`, so it hides when the pointer leaves and only
  the 8px reveal handle remains.
- Icons: GTK apps read the `Cosmic` theme while COSMIC read `DreamOS`, and a
  two-directory `hicolor` index in `~/.local/share/icons` hid fallback icons
  such as MDViewer. `02-identity.sh` now installs the override theme, restores
  the full hicolor index, and syncs the GTK portal. Thunar and the COSMIC app
  IDs are mapped to WhiteSur squircle icons.
- Theme font and icon fields in `CosmicTheme.{Dark,Light}/v2/` were still
  Open Sans, Noto Sans Mono and `Cosmic`, which overwrote gsettings whenever
  `apply_theme_global` ran. `appearance.sh` now writes the same SF Pro Text,
  JetBrainsMono and DreamOS values into the resolved theme.
- Notifications applet missing from the top panel: the rice's packaged
  `mako.service` is enabled for every graphical session and held
  `org.freedesktop.Notifications`, so `cosmic-notifications` could not start and
  the panel never received the applet fd. The installer and the rice now mask
  `mako.service` (Sway starts mako itself) and restart the daemon.

## [0.1.0] - 2026-10-12

### Added
- **Theme core**: pure-grayscale base with a single user-swappable accent:
  - Obsidian (dark, `#000000`) and Titan (light, `#FFFFFF`), tuned independently.
  - Default accent Signal blue `#4C8DFF`; curated accent palette + custom picker.
  - Muted functional semantics; accent-coloured 2px focus ring.
  - Standard density; corner radius standardised to 16 across all tiers.
- **macOS-like layout**: thin top menu bar + centred translucent dock.
  - Bar: Logo Menu · Workspaces · Clipboard · [centred clock] · WiFi · Bluetooth ·
    quick-settings · battery · notifications.
  - Dock: auto-hide, centred, 0.5 opacity, 16px radius.
- **Identity**: Papirus icons with grey folders; Vimix cursors; procedural
  hairline-grid wallpapers (dark + light); SF Pro Text UI font.
- **Features**: Logo Menu (hamburger icon) with launcher + power actions; clipboard
  history (Super+V); hot corners (waycorner); 3-finger gestures (libinput-gestures);
  utility applets (caffeine, privacy, sysinfo, pomodoro).
- **Session persistence**: systemd timer snapshots running apps; autostart restores
  them at login (`~/.config/dream-os/session-apps`).
- **Shortcuts**: Super+L locks; full window-arrangement set (Super+arrows, Shift+arrows,
  M/G/Y/X, workspaces 1-9).
- **Cross-app sync**: GTK font/cursor/icon settings; Qt platform theme; COSMIC
  auto-exports GTK/Qt colours.
- **Icon overrides**: DreamOS theme (inherits Papirus) with clearer lock/log-out/
  suspend/reboot/shutdown and bold window-control glyphs.
- **Greeter patch** (`patches/cosmic-greeter-center-login.patch`): centres the login
  block on the greeter **and** the lock screen (Pop/apt source build).
- **Docs**: `docs/` design, features, fonts, perf, greeter.
- **Tooling**: `justfile`, `bootstrap.sh`, `scripts/doctor.sh`,
  `scripts/greeter-center.sh` (build/install/rollback).

### Changed
- Corner radius unified to 16 (was 8/16/32); OSD toasts and window controls match.
- Clock/calendar moved to the centre of the menu bar.
- Active-window ring changed from the accent to a neutral grey (accent was too harsh).

### Fixed
- Papirus folder colour now set as root (system install).
- System package script no longer aborts on a single unavailable package;
  `libinput-gestures` installed from source where unpackaged.
- Logo Menu custom icon loads (SVG placed inside the sandboxed applet's config dir).

### Performance
- Frosted glass reduced: System-interface + applet blur off, strength Low, dock-only.
  Fixes workspace-overview lag on the Intel iGPU.

[Unreleased]: https://github.com/RicardoRonan/dream-os/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/RicardoRonan/dream-os/releases/tag/v0.1.0
