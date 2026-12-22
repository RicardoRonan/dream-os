# Rust control plane

`dream` is the Rust replacement for the Dream OS shell tools. The legacy Bash
and Python scripts remain in the tree as a fallback until every phase has been
verified on a live session.

## Build and install

```bash
cargo build --release --workspace
cargo install --path crates/dream-cli --root "$HOME/.local" --locked
dream --help
```

The `dream` binary is user-space only. It never writes with `sudo`; system
operations stay in the legacy `install/00-system-apt.sh` phase.

## Layout

```text
crates/dream-core/      paths, compatibility, RON merge, backups, theme renderers
crates/dream-cli/       the `dream` command tree
crates/dream-services/  mouse, DS4, Bluetooth, dock, session, media, HDMI
```

## Commands

```bash
dream compat                     # detected COSMIC version + commit per component
dream doctor                     # read-only health report
dream appearance apply           # theme, panel, dock, GTK/Qt, icons, cursor
dream appearance --dry-run apply
dream appearance revert
dream install all                # all user-space phases (theme … icons)
dream install identity --dry-run
dream install active-window      # optional upstream applet, built on demand
dream services install           # user systemd services
dream bt-autosuspend enable      # needs root; AX201 USB autosuspend rule
dream fix-login                  # needs root; restore display-manager alias
dream patches status             # local patch binaries vs installed commits
dream patches apply panel-invisible-handle
dream lock-screen build          # Cutefish lock/login greeter patch
dream lock-screen status
sudo dream lock-screen install
dream lock-screen revert
dream mouse                      # relay side buttons
dream ds4 tray                   # StatusNotifierItem battery tray
dream bt-xq watch                # SBC-XQ preference daemon
dream dock report                # unresolved window app IDs
dream media next
dream hdmi fix
dream session save
```

## Compatibility model

Dream OS does not hardcode a COSMIC release for ordinary configuration:

- Package versions are parsed from `dpkg-query`, `rpm`, or `pacman`; the
  Pop!_OS commit suffix is extracted when present.
- Config directories are discovered by scanning `~/.config/cosmic/<component>/vN`
  and choosing the newest version. `v1`/`v2` are not assumed.
- COSMIC 1.12 per-mode backgrounds and legacy `CosmicBackground` paths are both
  supported.
- Applets are discovered from Flatpak and host desktop entries. Unknown panel
  applets are preserved by the merge.
- The patch registry resolves the installed component commit instead of using a
  hardcoded build commit. If the patch does not apply, the command fails before
  replacing the running binary.

COSMIC changes that add config fields are handled by merging into the existing
RON where possible. A new schema version is a warning and a code change, not a
silent overwrite.

## Safety rules

- `--home` roots every path and child-process environment at a temporary home.
  Use it for staging and tests.
- Mutating appearance commands back up the affected paths first and update
  `~/.config/dream-os/backups/latest`.
- `dream appearance revert` restores that backup.
- `--dry-run` prints changes without writing.
- Patches build into a staged `.new` file and rename atomically. A failed build
  leaves the current binary untouched.
- The compositor and greeter are never restarted automatically. A patched
  compositor applies at the next login.
- `dream install` never enables the old shell patch scripts implicitly.

## Tests

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

The suite covers version parsing, RON preservation, panel and shortcut merges,
atomic backups, icon lookup, desktop-entry matching, theme rendering, service
unit generation, update parsing, battery parsing, SBC-XQ card selection, and
end-to-end CLI installs in a temporary home.

## Migration status

| Area | Rust | Notes |
|---|---|---|
| Theme/appearance/GTK/window controls | yes | `dream appearance`, `dream gtk-radius`, `dream window-controls` |
| Mouse relay | yes | `dream mouse`; needs the `input` group |
| DS4 battery tray | yes | `dream ds4`; SNI via Status Hub, no GTK |
| Bluetooth SBC-XQ | yes | `dream bt-xq` |
| Dock aliases + toplevel discovery | yes | `dream dock` |
| Session save/restore | yes | `dream session` |
| Media keys / HDMI resume | yes | `dream media`, `dream hdmi` |
| Install phases | yes | `dream install <phase>` |
| COSMIC patches | registry | Rebase per COSMIC epoch |
| Lock/login screen | yes | `dream lock-screen`; Cutefish greeter patch, media on lock only |
| Rice (niri + DMS) | legacy | QML shell; keep separate |
| CosmicShot / xboxdrv / libinput-gestures | legacy | External tools |
