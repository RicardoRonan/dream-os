use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "dream", version, about = "Dream OS control plane")]
pub struct Cli {
    /// Root a command at an alternate home directory (tests, staging).
    #[arg(long, global = true)]
    pub home: Option<PathBuf>,
    /// Repository root containing configs/ and assets/.
    #[arg(long, global = true)]
    pub repo: Option<PathBuf>,
    /// Print planned changes without writing.
    #[arg(long, global = true)]
    pub dry_run: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Verify the installed theme and services.
    Doctor {
        #[arg(long)]
        strict: bool,
    },
    /// Print detected COSMIC/packages compatibility.
    Compat,
    /// Apply the COSMIC theme seeds.
    Theme {
        #[command(subcommand)]
        action: ThemeAction,
    },
    /// Apply or inspect the appearance profile.
    Appearance {
        #[command(subcommand)]
        action: AppearanceAction,
    },
    /// Manage the GTK corner-radius/control blocks.
    GtkRadius {
        #[command(subcommand)]
        action: GtkAction,
    },
    /// Install or revert the derived window-control icon theme.
    WindowControls {
        #[command(subcommand)]
        action: WindowControlsAction,
    },
    /// Save or restore the desktop session.
    Session {
        #[command(subcommand)]
        action: SessionAction,
    },
    /// Run the mouse side-button relay.
    Mouse,
    /// Run or inspect the DualShock 4 battery tray.
    Ds4 {
        #[command(subcommand)]
        action: Ds4Action,
    },
    /// Run or apply the SBC-XQ Bluetooth profile preference.
    BtXq {
        #[command(subcommand)]
        action: BtXqAction,
    },
    /// Report, apply, or watch COSMIC dock aliases.
    Dock {
        #[command(subcommand)]
        action: DockAction,
    },
    /// Send a transport command to the active MPRIS player.
    Media { command: String },
    /// Fix or watch the external HDMI output after resume.
    Hdmi {
        #[command(subcommand)]
        action: HdmiAction,
    },
    /// Install, remove, or inspect the Dream OS user services.
    Services {
        #[command(subcommand)]
        action: ServicesAction,
    },
    /// Manage the COSMIC patch registry.
    Patches {
        #[command(subcommand)]
        action: PatchesAction,
    },
    /// Install a phase (theme, identity, desktop, features, crossapp, hotcorners, shortcuts, session, icons, active-window, all).
    Install { phase: Option<String> },
    /// Remove Dream OS-managed files recorded in the install manifest.
    Uninstall,
    /// Toggle the Intel AX201 Bluetooth USB autosuspend rule (needs root).
    BtAutosuspend {
        #[command(subcommand)]
        action: EnableDisable,
    },
    /// Restore the graphical display-manager alias (needs root).
    FixLogin,
    /// Build/install the Cutefish-style COSMIC lock and login screens.
    LockScreen {
        #[command(subcommand)]
        action: LockScreenAction,
    },
}

#[derive(Debug, Subcommand)]
pub enum ThemeAction {
    Apply,
    Doctor,
}

#[derive(Debug, Subcommand)]
pub enum AppearanceAction {
    Apply,
    DryRun,
    Doctor,
    Revert,
    Sync,
    Tokens,
}

#[derive(Debug, Subcommand)]
pub enum GtkAction {
    Apply,
    Remove,
}

#[derive(Debug, Subcommand)]
pub enum WindowControlsAction {
    Apply,
    Revert,
}

#[derive(Debug, Subcommand)]
pub enum SessionAction {
    Save,
    Restore,
}

#[derive(Debug, Subcommand)]
pub enum Ds4Action {
    Tray,
    Status,
    Diameter { value: u8 },
}

#[derive(Debug, Subcommand)]
pub enum BtXqAction {
    Watch,
    Apply,
}

#[derive(Debug, Subcommand)]
pub enum DockAction {
    Report,
    Apply,
    Watch,
    Map {
        app_id: String,
        name: String,
        icon: Option<String>,
        exec: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum HdmiAction {
    Fix,
    Watch,
}

#[derive(Debug, Subcommand)]
pub enum PatchesAction {
    Status,
    List,
    Apply { name: String },
    Revert { name: String },
}

#[derive(Debug, Subcommand)]
pub enum ServicesAction {
    Status,
    Install,
    Remove,
    Disable { name: String },
    Enable { name: String },
}

#[derive(Debug, Subcommand)]
pub enum EnableDisable {
    Enable,
    Disable,
}

#[derive(Debug, Subcommand)]
pub enum LockScreenAction {
    Build,
    Install {
        /// Greeter binary built by `dream lock-screen build`.
        #[arg(long)]
        binary: Option<PathBuf>,
    },
    Status,
    Revert,
}
