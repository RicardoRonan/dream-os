set shell := ["bash", "-uc"]

# Rust control plane (new path; legacy shell recipes remain below during migration)
dream := "cargo run --quiet -p dream-cli --"

# Build the Rust workspace
build:
    cargo build --release --workspace

# Install the dream binary into ~/.local/bin
install-binary:
    cargo install --path crates/dream-cli --root "$HOME/.local" --locked

# Verify with the Rust control plane
doctor-rust:
    {{dream}} --repo . doctor

# Apply an install phase with the Rust control plane
install-rust phase="all":
    {{dream}} --repo . install {{phase}}

# Build/install the optional Active Window applet with the Rust control plane
active-window-rust:
    {{dream}} --repo . install active-window

# Apply or inspect the Rust appearance profile
appearance-rust action="apply":
    {{dream}} --repo . appearance {{action}}

# Install or remove the Rust user services
services-rust action="status":
    {{dream}} --repo . services {{action}}

# Show COSMIC compatibility and the installed patch commit matches
compat:
    {{dream}} --repo . compat

patches:
    {{dream}} --repo . patches status

# Run the full Rust test suite
test-rust:
    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --all -- --check

# Run every user-space phase
install:
    bash install/01-theme.sh
    bash install/02-identity.sh
    bash install/03-desktop.sh
    bash install/04-features.sh
    bash install/05-crossapp.sh
    bash install/06-hotcorners.sh
    bash install/07-shortcuts.sh
    bash install/08-session.sh
    bash install/09-power-icons.sh

# Apply the Dream OS COSMIC theme (Dark Obsidian + Light Titan)
theme:
    bash install/01-theme.sh

# Wallpaper, cursors, icons
identity:
    bash install/02-identity.sh

# macOS-like panel + dock
desktop:
    bash install/03-desktop.sh

# Applets, gestures, features
features:
    bash install/04-features.sh

# GTK/Qt/font sync for third-party apps
crossapp:
    bash install/05-crossapp.sh

# Apply the macOS-structure appearance profile (WhiteSur icons, keep cursor)
macos:
    bash scripts/install-whitesur.sh --icons-only
    bash scripts/appearance.sh apply

# Revert the live appearance to the last backup
macos-revert:
    bash scripts/appearance.sh revert

# Show the live appearance values
appearance:
    bash scripts/appearance.sh doctor

# Re-apply GTK corner radii and window-control overrides after a theme change
gtk-radius:
    bash scripts/gtk-radius.sh apply

# Apply uniform thin window controls with red close on hover
window-controls:
    bash scripts/window-controls.sh apply

# Restore the window controls used before the last apply
window-controls-revert:
    bash scripts/window-controls.sh revert

# macOS-like hot corners (waycorner)
corners:
    bash install/06-hotcorners.sh

# Relay mouse back/forward buttons natively (needs the input group)
mouse:
    bash scripts/mouse-buttons.sh

# Install or repair CosmicShot screenshot annotation
cosmicshot:
    bash scripts/install-cosmicshot.sh

# Build/install the optional Active Window applet (live app name in the bar)
active-window:
    bash scripts/install-active-window.sh

# Prefer SBC-XQ on Bluetooth devices that offer the profile
bt-xq:
    bash scripts/bt-sbc-xq.sh install

# DualShock 4 battery tray ( tray icon, charging label, low-battery notify )
ds4:
    bash scripts/ds4-battery-tray.sh install
ds4-off:
    bash scripts/ds4-battery-tray.sh remove

# DS4 tray pin icon diameter (1-10 of the 48px dock icons; default 5 = 24px)
ds4-diameter:
    bash scripts/ds4-diameter.sh
# DS4 -> virtual Xbox 360 pad bridge (needs xboxdrv: sudo apt install -y xboxdrv)
ds4-xboxdrv:
    bash scripts/ds4-xboxdrv.sh install

# App auto-updater (timer + run)
app-updates:
    systemctl --user enable --now app-updates.timer
    ~/.local/bin/app-updates || true

# Vitals system monitor (vitals-daemon + vitals-cosmic)
vitals:
    pgrep -x vitals-daemon >/dev/null || setsid -f ~/.local/bin/vitals-daemon
    pgrep -x vitals-cosmic >/dev/null || setsid -f ~/.local/bin/vitals-cosmic

# Waybar status bar
waybar:
    systemctl --user enable --now waybar.service

# Waycorner macOS-style hot corners
waycorner:
    pgrep -x waycorner >/dev/null || setsid -f ~/.local/bin/waycorner --config ~/.config/waycorner/config.toml

# Spotify client
spotify:
    pgrep -x spotify >/dev/null || setsid -f ~/.local/bin/spotify

# Subtitle manager (autofetch path + service)
subs:
    systemctl --user enable --now subs-autofetch.path
    systemctl --user enable --now subs-autofetch.service
    systemctl --user restart subs-autofetch.service 2>/dev/null || true

# HDMI resume fix
hdmi-resume:
    systemctl --user enable --now hdmi-resume.service

# Weylus: remote screen share (circles? local build)
weylus:
    systemctl --user enable --now weylus.service

# Restore stock mako notifications (COSMIC owns the Notifications name)
mako:
    systemctl --user unmask --now mako.service

# Open Clip Keep
clip:
    flatpak run io.github.marcelogomes90.cosmic-ext-applet-clip-keep --toggle

# Local cosmic-launcher with subtle open and Alt+Tab animations
launcher-alt-tab:
    bash scripts/launcher-alt-tab-animation.sh install
launcher-alt-tab-off:
    bash scripts/launcher-alt-tab-animation.sh remove

# Local cosmic-app-library with a subtle open animation
app-library-open-animation:
    bash scripts/app-library-open-animation.sh install
app-library-open-animation-off:
    bash scripts/app-library-open-animation.sh remove

# Build and install both panel open animations
panel-open-animation:
    bash scripts/launcher-alt-tab-animation.sh install
    bash scripts/app-library-open-animation.sh install
panel-open-animation-off:
    bash scripts/launcher-alt-tab-animation.sh remove
    bash scripts/app-library-open-animation.sh remove

# Disable USB autosuspend on the Intel AX201 Bluetooth adapter
bt-autosuspend:
    bash scripts/bt-no-autosuspend.sh install
bt-autosuspend-off:
    bash scripts/bt-no-autosuspend.sh remove

# Build a local cosmic-panel that hides the auto-hide handle until hover
panel-handle:
    bash scripts/panel-handle.sh install

# Restore the stock cosmic-panel and the visible 8px handle
panel-handle-off:
    bash scripts/panel-handle.sh remove

# Wider window corner grab zones (patched compositor; log out/in to apply)
compositor-corners:
    bash scripts/compositor-corner-grab.sh install

# Remove the local cosmic-comp override
compositor-corners-off:
    bash scripts/compositor-corner-grab.sh remove

# Keyboard shortcuts (Super+Space launcher, lock, window arrangement)
shortcuts:
    bash install/07-shortcuts.sh

# Session persistence (restore apps after login)
session:
    bash install/08-session.sh

# Clearer power/session icons
icons:
    bash install/09-power-icons.sh

# Install the rice flavour (niri + DankMaterialShell, needs sudo for deps)
rice:
    bash rice/install-rice.sh

# Only (re)copy the rice configs (user-space)
rice-configs:
    bash rice/install-rice.sh configs

# Dev mode: run the rice nested in a window (no logout, no GPU issues)
rice-dev:
    bash rice/dev.sh

# Remove Dream OS files (keeps backups)
uninstall:
    bash install/10-uninstall.sh

# Restore the login screen if the machine boots to a TTY (needs sudo)
fix-login:
    sudo bash scripts/restore-login-screen.sh

# Show boot timing and slow units
boot-status:
    bash scripts/boot-tune.sh status

# Apply safe boot-time tuning (needs sudo)
boot-tune:
    sudo bash scripts/boot-tune.sh apply

# Revert boot-time tuning (needs sudo)
boot-tune-revert:
    sudo bash scripts/boot-tune.sh revert

# Verify installed tooling and applied theme
doctor:
    bash scripts/doctor.sh

# System packages (requires sudo)
system:
    sudo bash install/00-system-apt.sh

# Setup wizard: migrate to the Dream OS theme (theme, identity, panel/dock, cross-app sync, macOS structure, verify)
migrate:
    bash scripts/theme-wizard.sh

# Run a single migrate wizard step by number
migrate-step N:
    bash scripts/theme-wizard.sh --step N

# List migrate wizard steps
migrate-list:
    bash scripts/theme-wizard.sh --list

# Show available recipes
default:
    @just --list
