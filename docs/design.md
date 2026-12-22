# Design

Dream OS is a **monochrome** theme: a pure grayscale base, with a **single**
color (the accent) as the only chroma. Depth comes from hairlines and flat
surface steps, not shadows.

## Principles

- **One color.** Everything is neutral except the accent, so any accent the user
  picks stays in harmony.
- **Lines, not shadows.** Windows use a 1px hairline border and 14px corners,
  not drop shadows. Tiled and maximized windows stay square.
- **Two independent faces.** Obsidian (dark) and Titan (light) are tuned
  separately, not a naive inversion.
- **Legibility first.** SF Pro Text for UI, SF Mono for code.

## Tokens

### Obsidian (dark)

| Token | Value | Role |
|-------|-------|------|
| background | `#000000` | true black base |
| primary container | `#0D0D0D` | cards / panels |
| secondary container | `#171717` | higher elevation |
| text tint | `#F2F2F2` | near-white text |
| accent | `#4C8DFF` | default (Signal blue) |
| success / warning / destructive | `#4C9A5E` / `#C79A3A` / `#C75C5C` | muted, functional |

### Titan (light)

| Token | Value | Role |
|-------|-------|------|
| background | `#FFFFFF` | true white base |
| primary container | `#F7F7F7` | cards / panels |
| secondary container | `#EFEFEF` | higher elevation |
| text tint | `#0A0A0A` | near-black text |
| accent | `#2F6FE0` | default (light-mode blue) |

### Shape & density (both)

| Token | Value |
|-------|-------|
| corner radii | 8px xs / 10px s / 12px m / 14px l; 0 for flush edges; 160px pills |
| dock | 12px (matches window corners) |
| spacing | Standard density (`space_m` = 24) |
| active window hint | grey, 1px |
| tiled gaps | (0, 8) |

### Radius

The radius scale is concentric, not one value everywhere:

- `8px` for checkboxes, icon buttons and tags.
- `10px` for inputs, menu items and small cards.
- `12px` for cards, dialogs and the floating dock.
- `14px` for windows, popovers and large sheets.
- `0` for the full-width top bar and for tiled, maximized and fullscreen windows.
- `160px` (`radius_xl`) for pill controls.

### Buttons

Confirmation buttons are pills in every toolkit:

- **Primary** (confirm, save, unlock): filled with the accent, accent text colour.
- **Destructive** (delete, discard, shut down): filled with the destructive red.
- **Secondary** (cancel and other dialog choices): a neutral fill, 10% of the
  text colour.

COSMIC's own dialogs (log out, restart, shut down, password prompts) draw these
from the theme's accent and `radius_xl`. GTK 3/4 and libadwaita dialogs get the
same look from the `dream-os-buttons` section of `configs/gtk/gtk-radius.css`,
which uses the colours COSMIC exports to GTK, so they follow the accent and
light/dark mode and are re-applied after COSMIC rewrites `gtk.css`.

GTK apps do not read the COSMIC theme, so `configs/gtk/gtk-radius.css` is appended
to `~/.config/gtk-{3,4}.0/gtk.css` by `scripts/gtk-radius.sh`. COSMIC rewrites
those files whenever the theme or accent changes, so a systemd user timer
re-applies the block every two minutes. Re-run it by hand with `just gtk-radius`.
A path unit was tried first, but it watched the same files the service writes
and could hit systemd's start limit.

### macOS profile

`scripts/appearance.sh` is the single source of truth for the macOS-structure
profile. It writes the same tokens to COSMIC, CosmicTk, the panel, the dock,
GTK 3/4, Qt 5/6, Flatpak and gsettings. A systemd path unit watches COSMIC's
dark/light mode and rewrites the toolkit settings as soon as it changes:

- Top bar: full width, flush, XS, opaque, clock at the far right.
- Dock: 48px icons (size L), 12px radius, 0.5 opacity, 8px spacing, 8px padding,
  auto-hide always, 4px margin and an 8px reveal handle. With the optional
  patched panel the handle is 16px and stays invisible until hover. It does not
  reserve space, so maximized windows fill the screen behind it. The top bar
  still reserves its 32px menu bar.
- Icons: DreamOS overrides inherit `WhiteSur-grey-dark`, then Papirus and
  hicolor. COSMIC app IDs are mapped to WhiteSur squircles in
  `configs/icons/cosmic-app-map.tsv`.
- Cursor: `Vimix-cursors` at 24px, kept from the base theme. The theme is
  linked under `~/.icons` for Xcursor, XWayland and Qt, with Vimix aliases for
  the drag and resize names the theme omits.
- Fonts: SF Pro Text 10.5 (about 14px), JetBrainsMono Nerd Font 10.5.
- Header bars: `Compact` density; interface density stays `Standard`.
- Floating windows are clipped to the 14px window radius, so app-drawn
  borders (Firefox, OpenCode, Electron) follow the same corners. Tiled
  windows stay square.
- A two-minute user timer resyncs the theme font/icon fields after COSMIC
  regenerates the resolved theme on login or accent changes.
- Window controls use a derived `DreamOS-Monochrome` theme. It inherits the
  Monochrome pack and replaces only minimize, maximize, restore and close with
  16×16, 1.5px stroked glyphs, installed in both `scalable/actions` and
  `actions/symbolic`. Close turns red on hover. COSMIC symlinks both `gtk.css`
  files to one generated stylesheet, so each file is replaced with a wrapper
  that imports that stylesheet and carries GTK3 or GTK4 specific rules. The
  wrapper is re-applied by the same timer that restores corner radii. The
  apply step sets `decoration_preference: ClientSide` so apps draw controls with
  those assets.

Apply with `just macos`; revert the live settings with `just macos-revert`.
Window controls are applied by `just install` and the setup wizard, or on their
own with `just window-controls`; `just window-controls-revert` restores the
previous values. The GTK block is only written while they are on.
The full profile is optional. The base theme still works without it.

## How it is applied

Authoring happens in `configs/cosmic/dream-os-{dark,light}.ron` (a COSMIC `ThemeBuilder`).
COSMIC expands these into the resolved theme and writes it to
`~/.config/cosmic/com.system76.CosmicTheme.{Dark,Light}/v2/` using hex color
strings. The apply step is:

```bash
cosmic-settings appearance import configs/cosmic/dream-os-dark.ron
cosmic-settings appearance import configs/cosmic/dream-os-light.ron
```

Colors are derived by COSMIC from a few seeds via OKLCH (hover, pressed,
disabled, on-text), so the `.ron` only carries seeds. To change the look, edit the
seeds and re-import; both faces stay in sync.

## Accent

`accent` is the one user-swappable seed. Users change it in Settings -> Desktop ->
Appearance (curated palette + custom picker); the change re-derives the whole
theme while preserving contrast.
