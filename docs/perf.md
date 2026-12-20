# Performance

Dream OS aims to stay smooth on integrated GPUs (ThinkPad P15: Intel UHD +
Quadro T1000). The main cost in COSMIC is **frosted-glass blur**, which is
recomputed per frame.

## Current posture

| Setting | Value | Why |
|---------|-------|-----|
| `frosted` (strength) | **Low** | light blur at a modest cost |
| `frosted_panel` | on | the dock glass (visible only when the dock shows) |
| `frosted_system_interface` | **off** | the workspace overview / launcher blur the whole desktop each frame — the main lag source |
| `frosted_applets` | **off** | popups don't need blur |
| `frosted_windows` | on | floating COSMIC windows are translucent |
| `frosted_maximized_apps` | on | maximized COSMIC windows stay translucent |
| Panel opacity | 1.0 | top bar is opaque (no blur needed) |
| Dock opacity | 0.5 | translucent; shows the wallpaper through it |
| Dock size | L (48px icons) | macOS-like; larger icons, same blur area |

Blur therefore covers the dock, floating windows and maximized COSMIC windows.
The top bar stays opaque and the workspace overview (Super+W) does not blur.
GTK, Electron and XWayland apps decide their own window background, so many of
them stay opaque even when the theme enables frosted windows.

## Boot time

Current boot on the ThinkPad P15 is about 38 seconds to the end of
`graphical.target`, but the login screen appears around 29 seconds. The
breakdown is roughly firmware 8.7s, systemd-boot 4.9s, kernel 12.7s and
greeter 2.6s.

The largest controllable delay is i915 LSPCON/HPD polling. It logs
`LSPCON init failed on port D` every couple of seconds during boot. The external
AOC monitor is on the NVIDIA HDMI output, so the Intel LSPCON probe is unused.
`scripts/boot-tune.sh` tests `drm_kms_helper.poll=0` for this, shortens the
systemd-boot menu timeout, disables `NetworkManager-wait-online`, and switches
Docker to socket activation. All changes are reversible:

```bash
just boot-status
just boot-tune          # asks for sudo
just boot-tune-revert
```

`NetworkManager-wait-online` accounts for most of the final 8 seconds to
`graphical.target`, but it runs after the greeter and does not delay the login
screen. Firmware time is Lenovo POST; enable Fast Boot in the BIOS to reduce it.
A full LSPCON fix needs a kernel change, not a COSMIC setting.

## Hybrid GPU buffer imports

On ThinkPad P15, `cosmic-comp` renders on NVIDIA `renderD129` while some app
buffers come from Intel `renderD128` with `I915_y_tiled_ccs`. COSMIC cannot import
those buffers and logs `Failed to render texture ... import for wrong devices`.
That drops frames independently of blur. Upstream reports:
[cosmic-comp#2782](https://github.com/pop-os/cosmic-comp/issues/2782),
[#2658](https://github.com/pop-os/cosmic-comp/issues/2658),
[#2752](https://github.com/pop-os/cosmic-comp/issues/2752).

`scripts/appearance.sh` sets `INTEL_DEBUG=noccs` in
`~/.config/environment.d/dream-os.conf` and in the user Flatpak override. This
stops Intel CCS buffers from being produced. It takes effect after logout/login.
Check with:

```bash
journalctl --user -b -o cat -g 'Failed to render texture' | wc -l
```

Panel and dock layer settings are not the bottleneck. Do not change
`exclusive_zone`, `anchor_gap`, `autohide`, fractional scaling or VRR to fix this.

## If it still stutters

Turn blur off entirely (keeps translucent surfaces, just unblurred):

```bash
# in configs/cosmic/dream-os-{dark,light}.ron set:
#   is_frosted: false,
#   frosted_panel: false,
#   frosted_windows: false,
#   frosted_maximized_apps: false,
# then:
cd ~/Projects/dream-os && just theme
```

Or via Settings -> Desktop -> Appearance -> Frosted glass (uncheck all). The
maximized-apps toggle is not exposed in COSMIC 1.11 Settings; edit the theme
file or the Builder config for that one.

## Other notes

- **macOS profile blur:** the top panel stays opaque. The dock and COSMIC
  windows are frosted. Increasing the dock to size L changes icon geometry, not
  the blur area. If large windows stutter, set `frosted_windows: false` and
  `frosted_maximized_apps: false` first; if the dock itself stutters, set
  `frosted_panel: false` and raise dock opacity to 0.85.
- **Background timers:** `dream-os-appearance.timer` runs every two minutes and
  also keeps the GTK override blocks in place; it writes nothing when all values
  already match. `dream-os-gtk-radius.timer` only runs when that sync is off.
- **Session snapshot:** every five minutes, with one process listing matched
  against all desktop entries in a single pass.
- **Mouse:** no relay runs by default. `just mouse-chords` passes every motion
  event through Python, so enable it only for apps that need it.

- **Applets are per-output.** With two monitors, each panel applet runs once per
  monitor (status area, clock, battery, etc.). That is normal, not a leak.
- Orphaned applets can survive a panel restart. If counts look inflated:
  ```bash
  for p in $(pgrep -f 'cosmic-applet-|cosmic-ext-applet-'); do kill "$p"; done
  pkill -x cosmic-panel   # session restarts it cleanly
  ```
  (Use `pkill -f`, not `pkill -x`: process names truncate at 15 chars.)
- **Display scale:** keep integer scaling (100%/200%). Fractional scaling costs
  more on iGPUs.
- **Wallpaper:** a raster image (JPEG/PNG) costs less than a large styled SVG.
- **Animations:** COSMIC 1.10 has no user-facing "reduced motion" switch yet.
- **Hot corners / gestures** (`waycorner`, `libinput-gestures`) are lightweight;
  disable them only if you don't use them.

## Animations

COSMIC 1.11 exposes **no user-facing animation settings** for the launcher or
App Library. Dream OS adds their open motion with patched binaries; see
`docs/animations.md`. The only tunable config transition is the dock/panel
hide-show animation:

`~/.config/cosmic/com.system76.CosmicPanel.Dock/v1/autohide_behavior`
- `transition_time` (ms) — slide duration
- `wait_time` (ms) — delay before hiding
- `unhide_delay` (ms) — delay before showing
- `handle_size` (px) — height of the hidden strip that catches the pointer

Dream OS uses `transition_time: 200`, `unhide_delay: 0` and a reveal handle of
8px with the stock panel, or 16px with the optional patched panel (the strip
stays transparent until hover). It also sets `margin: 4` (and `anchor_gap: true`):
the hidden strip sits at the very bottom edge instead of 12 px above it.

### Dock reveal on multiple displays

COSMIC 1.10/1.11 can fail to reveal an auto-hidden dock on a display that is
stacked vertically, because the bottom-edge hover area is hit-tested against the
wrong output. Upstream: `pop-os/cosmic-panel#656`. A small `margin`, a larger
`handle_size` and `unhide_delay: 0` make the strip much easier to hit, but the
root cause is in cosmic-comp. The optional invisible-handle patch only removes
the visible tab; it does not change hit-testing. Moving the affected output a
few pixels vertically in Display settings is the upstream workaround.
