use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use dream_core::appearance::{self, ApplyOptions};
use dream_core::compat::{Compat, require_supported};
use dream_core::doctor;
use dream_core::paths::Paths;
use dream_core::process::SystemRunner;
use dream_core::theme::Tokens;
use dream_core::{gtk, window_controls};

use crate::cli::{
    AppearanceAction, BtXqAction, Command, DockAction, Ds4Action, EnableDisable, GtkAction,
    HdmiAction, LockScreenAction, PatchesAction, ServicesAction, SessionAction, ThemeAction,
    WindowControlsAction,
};

pub struct Context_ {
    pub paths: Paths,
    pub repo: PathBuf,
    pub runner: SystemRunner,
    pub dry_run: bool,
}

impl Context_ {
    pub fn compat(&self) -> Compat {
        Compat::detect(&self.paths, &self.runner)
    }

    pub fn tokens(&self) -> Tokens {
        Tokens::load(&self.paths)
            .unwrap_or_default()
            .with_font_fallback(&self.runner)
    }
}

pub fn run(command: Command, ctx: &Context_) -> Result<i32> {
    match command {
        Command::Doctor { strict } => doctor(strict, ctx),
        Command::Compat => compat(ctx),
        Command::Theme { action } => theme(action, ctx),
        Command::Appearance { action } => appearance(action, ctx),
        Command::GtkRadius { action } => gtk_radius(action, ctx),
        Command::WindowControls { action } => window_controls(action, ctx),
        Command::Session { action } => session(action, ctx),
        Command::Mouse => mouse(ctx),
        Command::Ds4 { action } => ds4(action, ctx),
        Command::BtXq { action } => bt_xq(action, ctx),
        Command::Dock { action } => dock(action, ctx),
        Command::Media { command } => media(&command, ctx),
        Command::Hdmi { action } => hdmi(action, ctx),
        Command::Services { action } => services(action, ctx),
        Command::Patches { action } => patches(action, ctx),
        Command::Install { phase } => install(phase, ctx),
        Command::Uninstall => uninstall(ctx),
        Command::BtAutosuspend { action } => bt_autosuspend(action, ctx),
        Command::FixLogin => fix_login(ctx),
        Command::LockScreen { action } => lock_screen(action, ctx),
    }
}

fn doctor(strict: bool, ctx: &Context_) -> Result<i32> {
    let compat = ctx.compat();
    let mut report = doctor::run(&ctx.paths, &compat, &ctx.runner);
    if let Ok(registry) =
        dream_core::patches::PatchRegistry::load(&ctx.repo.join("patches/registry.toml"))
    {
        for (name, state) in dream_core::patches::status(&ctx.paths, &compat, &registry) {
            match state {
                dream_core::patches::PatchState::Missing => {
                    report.add(name, doctor::Status::Ok, "not installed");
                }
                dream_core::patches::PatchState::System => {
                    report.add(name, doctor::Status::Warn, "system component; manual");
                }
                dream_core::patches::PatchState::Present { commit, matches } => {
                    report.add(
                        name,
                        if matches {
                            doctor::Status::Ok
                        } else {
                            doctor::Status::Warn
                        },
                        format!("local binary, commit {}", commit.as_deref().unwrap_or("-")),
                    );
                }
            }
        }
    }
    print!("{}", report.render());
    println!(
        "\n{} failure(s), {} warning(s)",
        report.failures(),
        report.warnings()
    );
    if report.failures() > 0 || (strict && report.warnings() > 0) {
        Ok(1)
    } else {
        Ok(0)
    }
}

fn compat(ctx: &Context_) -> Result<i32> {
    let compat = ctx.compat();
    println!("{}", compat.summary());
    for (name, package) in &compat.packages {
        println!(
            "  {name:<18} {:<10} {:<10} commit {}",
            package.version.to_string(),
            package.raw,
            package.commit.as_deref().unwrap_or("-")
        );
    }
    if compat.config_versions.is_empty() {
        println!("  no versioned COSMIC config directories found");
    }
    Ok(0)
}

fn theme(action: ThemeAction, ctx: &Context_) -> Result<i32> {
    match action {
        ThemeAction::Apply => {
            let compat = ctx.compat();
            require_supported(&compat)?;
            let tokens = ctx.tokens();
            if ctx.dry_run {
                println!("would import {} theme seeds", ctx.repo.display());
            } else {
                tokens.import_themes(&ctx.runner, &ctx.repo)?;
                tokens.apply_resolved(&ctx.paths, &compat, false)?;
            }
            println!("theme applied");
            Ok(0)
        }
        ThemeAction::Doctor => {
            let tokens = ctx.tokens();
            println!("{}", tokens.render_corner_radii());
            Ok(0)
        }
    }
}

fn appearance(action: AppearanceAction, ctx: &Context_) -> Result<i32> {
    match action {
        AppearanceAction::Apply | AppearanceAction::DryRun => {
            let compat = ctx.compat();
            require_supported(&compat)?;
            let tokens = ctx.tokens();
            let dry_run = ctx.dry_run || matches!(action, AppearanceAction::DryRun);
            let report = appearance::apply(
                &ctx.paths,
                &compat,
                &tokens,
                &ctx.repo,
                &ctx.runner,
                &ApplyOptions {
                    dry_run,
                    restart_panel: !dry_run
                        && std::env::var("DREAM_OS_RESTART_PANEL").as_deref() == Ok("1"),
                    ..Default::default()
                },
            )?;
            if let Some(backup) = report.backup {
                println!("backup: {}", backup.display());
            }
            for change in report.changed {
                println!("  {change}");
            }
            for warning in report.warnings {
                eprintln!("warning: {warning}");
            }
            println!(
                "{}",
                if dry_run {
                    "dry run complete"
                } else {
                    "appearance applied"
                }
            );
            Ok(0)
        }
        AppearanceAction::Doctor | AppearanceAction::Tokens => {
            let report = doctor::run(&ctx.paths, &ctx.compat(), &ctx.runner);
            print!("{}", report.render());
            Ok(if report.failures() > 0 { 1 } else { 0 })
        }
        AppearanceAction::Revert => {
            let manifest = appearance::revert(&ctx.paths)?;
            println!(
                "restored {} entries from backup {}",
                manifest.entries.len(),
                manifest.id
            );
            Ok(0)
        }
        AppearanceAction::Sync => {
            let compat = ctx.compat();
            let tokens = ctx.tokens();
            let changed = appearance::sync(
                &ctx.paths,
                &compat,
                &tokens,
                &ctx.repo,
                &ctx.runner,
                ctx.dry_run,
            )?;
            for path in changed {
                println!("  {}", path.display());
            }
            Ok(0)
        }
    }
}

fn gtk_radius(action: GtkAction, ctx: &Context_) -> Result<i32> {
    match action {
        GtkAction::Apply => {
            let radius = std::fs::read_to_string(ctx.repo.join("configs/gtk/gtk-radius.css"))
                .unwrap_or_else(|_| dream_core::appearance::RADIUS_CSS.to_string());
            let controls3 =
                std::fs::read_to_string(ctx.repo.join("configs/gtk/gtk3-window-controls.css"))
                    .unwrap_or_else(|_| dream_core::appearance::CONTROLS_GTK3_CSS.to_string());
            let controls4 =
                std::fs::read_to_string(ctx.repo.join("configs/gtk/gtk4-window-controls.css"))
                    .unwrap_or_else(|_| dream_core::appearance::CONTROLS_GTK4_CSS.to_string());
            let changed = gtk::apply(&ctx.paths, &radius, &controls3, &controls4, ctx.dry_run)?;
            for path in changed {
                println!("  {path}");
            }
            Ok(0)
        }
        GtkAction::Remove => {
            for path in gtk::gtk_css_paths(&ctx.paths) {
                let existing = std::fs::read_to_string(&path).unwrap_or_default();
                let stripped =
                    gtk::replace_block(&existing, gtk::RADIUS_BEGIN, gtk::RADIUS_END, "");
                let stripped =
                    gtk::replace_block(&stripped, gtk::CONTROLS_BEGIN, gtk::CONTROLS_END, "");
                if !ctx.dry_run {
                    std::fs::write(&path, stripped)?;
                }
            }
            Ok(0)
        }
    }
}

fn window_controls(action: WindowControlsAction, ctx: &Context_) -> Result<i32> {
    match action {
        WindowControlsAction::Apply => {
            let report = window_controls::apply(
                &ctx.paths,
                &ctx.compat(),
                &ctx.repo,
                &ctx.runner,
                ctx.dry_run,
            )?;
            for change in report.changed {
                println!("  {change}");
            }
            for warning in report.warnings {
                eprintln!("warning: {warning}");
            }
            Ok(0)
        }
        WindowControlsAction::Revert => {
            window_controls::revert(&ctx.paths)?;
            println!("window controls reverted");
            Ok(0)
        }
    }
}

fn session(action: SessionAction, ctx: &Context_) -> Result<i32> {
    let list = ctx.paths.dream_config().join("session-apps");
    match action {
        SessionAction::Save => {
            let saved = dream_services::session::save(&ctx.paths, &list)?;
            println!("saved {} app(s) to {}", saved.len(), list.display());
            Ok(0)
        }
        SessionAction::Restore => {
            let launched = dream_services::session::restore(
                &ctx.paths,
                &list,
                std::time::Duration::from_secs(3),
            )?;
            println!("launched {} app(s)", launched.len());
            Ok(0)
        }
    }
}

fn mouse(ctx: &Context_) -> Result<i32> {
    let _ = ctx;
    dream_services::mouse::run(dream_services::mouse::MouseConfig::default())?;
    Ok(0)
}

fn ds4(action: Ds4Action, ctx: &Context_) -> Result<i32> {
    match action {
        Ds4Action::Tray => {
            dream_services::ds4::run(&ctx.paths, false)?;
            Ok(0)
        }
        Ds4Action::Status => {
            let state = dream_services::ds4::read_battery()?;
            println!("present: {}", state.present);
            println!("battery: {}", state.label());
            println!("power:   {}", state.status.label());
            println!("source:  {}", state.source);
            Ok(0)
        }
        Ds4Action::Diameter { value } => {
            let mut settings = dream_services::ds4::Settings::load(&ctx.paths);
            settings.diameter = value.clamp(1, 10);
            dream_core::atomic::write_if_changed(
                &dream_services::ds4::Settings::path(&ctx.paths),
                toml::to_string_pretty(&settings)?,
            )?;
            println!(
                "DS4 pin diameter: {} of 10 ({}px)",
                settings.diameter,
                settings.diameter_px()
            );
            Ok(0)
        }
    }
}

fn bt_xq(action: BtXqAction, ctx: &Context_) -> Result<i32> {
    match action {
        BtXqAction::Watch => {
            let _ = ctx;
            dream_services::bt_xq::run()?;
            Ok(0)
        }
        BtXqAction::Apply => {
            let switched = dream_services::bt_xq::apply_current(&ctx.runner)?;
            for card in switched {
                println!("switched {card} -> {}", dream_services::bt_xq::PROFILE);
            }
            Ok(0)
        }
    }
}

fn dock(action: DockAction, ctx: &Context_) -> Result<i32> {
    match action {
        DockAction::Report => {
            for (app_id, title, resolved) in dream_services::dock::report(&ctx.paths)? {
                match resolved {
                    Some(name) => println!("{app_id:<38} {title:<40} {name}"),
                    None => println!("{app_id:<38} {title:<40} UNRESOLVED"),
                }
            }
            Ok(0)
        }
        DockAction::Apply => {
            let written = dream_services::dock::apply(&ctx.paths)?;
            println!("{} alias file(s) managed", written.len());
            Ok(0)
        }
        DockAction::Watch => {
            dream_services::dock::watch(&ctx.paths, true, true)?;
            Ok(0)
        }
        DockAction::Map {
            app_id,
            name,
            icon,
            exec,
        } => {
            let mapping = dream_services::dock::Mapping {
                app_id: app_id.clone(),
                name,
                icon: icon.unwrap_or_default(),
                exec: exec.unwrap_or_default(),
            };
            dream_services::dock::save_mapping(
                &dream_services::dock::mapping_path(&ctx.paths),
                &mapping,
            )?;
            dream_services::dock::write_alias(&ctx.paths, &mapping)?;
            println!("mapped {app_id}");
            Ok(0)
        }
    }
}

fn media(command: &str, ctx: &Context_) -> Result<i32> {
    let command = dream_services::media::Command::parse(command)
        .with_context(|| format!("unknown media command: {command}"))?;
    let _ = ctx;
    dream_services::media::run(command)?;
    Ok(0)
}

fn hdmi(action: HdmiAction, ctx: &Context_) -> Result<i32> {
    match action {
        HdmiAction::Fix => {
            let output = std::env::var("HDMI_OUT")
                .unwrap_or_else(|_| dream_services::hdmi::DEFAULT_OUTPUT.to_string());
            let fixed = dream_services::hdmi::fix(&ctx.runner, &output);
            println!(
                "{}",
                if fixed {
                    "output cycled"
                } else {
                    "nothing to do"
                }
            );
            Ok(0)
        }
        HdmiAction::Watch => {
            let output = std::env::var("HDMI_OUT")
                .unwrap_or_else(|_| dream_services::hdmi::DEFAULT_OUTPUT.to_string());
            dream_services::hdmi::watch(&ctx.runner, output)?;
            Ok(0)
        }
    }
}

fn services(action: ServicesAction, ctx: &Context_) -> Result<i32> {
    match action {
        ServicesAction::Status => {
            for (name, enabled) in dream_core::services::status(&ctx.paths, &ctx.runner) {
                println!(
                    "  {name:<36} {}",
                    if enabled { "enabled" } else { "disabled" }
                );
            }
            Ok(0)
        }
        ServicesAction::Install => {
            let changed = dream_core::services::install(&ctx.paths, &ctx.runner, ctx.dry_run)?;
            for path in changed {
                println!("  {path}");
            }
            println!("services installed");
            Ok(0)
        }
        ServicesAction::Remove => {
            dream_core::services::remove(&ctx.paths, &ctx.runner)?;
            println!("services removed");
            Ok(0)
        }
        ServicesAction::Disable { name } => {
            dream_core::services::set_enabled(&ctx.paths, &ctx.runner, &name, false, ctx.dry_run)?;
            println!("{name} disabled");
            Ok(0)
        }
        ServicesAction::Enable { name } => {
            dream_core::services::set_enabled(&ctx.paths, &ctx.runner, &name, true, ctx.dry_run)?;
            println!("{name} enabled");
            Ok(0)
        }
    }
}

fn patches(action: PatchesAction, ctx: &Context_) -> Result<i32> {
    let registry_path = ctx.repo.join("patches/registry.toml");
    let registry = dream_core::patches::PatchRegistry::load(&registry_path)?;
    let compat = ctx.compat();
    match action {
        PatchesAction::List => {
            for patch in &registry.patch {
                println!(
                    "{:<32} {:<18} tested {}",
                    patch.name,
                    patch.package,
                    patch.tested.as_deref().unwrap_or("-")
                );
            }
            Ok(0)
        }
        PatchesAction::Status => {
            println!("{}", compat.summary());
            for (name, state) in dream_core::patches::status(&ctx.paths, &compat, &registry) {
                match state {
                    dream_core::patches::PatchState::Missing => {
                        println!("  {name:<32} not installed");
                    }
                    dream_core::patches::PatchState::System => {
                        println!("  {name:<32} system component (manual)");
                    }
                    dream_core::patches::PatchState::Present { commit, matches } => {
                        println!(
                            "  {name:<32} local {} commit {}",
                            if matches { "OK" } else { "STALE" },
                            commit.as_deref().unwrap_or("-")
                        );
                    }
                }
            }
            Ok(0)
        }
        PatchesAction::Apply { name } => {
            let path = dream_core::patches::apply(
                &ctx.paths,
                &compat,
                &registry,
                &ctx.repo,
                &name,
                &ctx.runner,
                ctx.dry_run,
            )?;
            println!("installed {}", path.display());
            Ok(0)
        }
        PatchesAction::Revert { name } => {
            dream_core::patches::revert(&ctx.paths, &registry, &name)?;
            println!("reverted {name}");
            Ok(0)
        }
    }
}

fn install(phase: Option<String>, ctx: &Context_) -> Result<i32> {
    let phase = phase.unwrap_or_else(|| "all".to_string());
    let parsed = dream_core::install::Phase::parse(&phase)
        .with_context(|| format!("unknown install phase: {phase}"))?;
    let compat = ctx.compat();
    require_supported(&compat)?;
    let tokens = ctx.tokens();
    let report = dream_core::install::install(
        &ctx.paths,
        &compat,
        &tokens,
        &ctx.repo,
        &ctx.runner,
        parsed,
        ctx.dry_run,
    )?;
    for change in report.changed {
        println!("  {change}");
    }
    for warning in report.warnings {
        eprintln!("warning: {warning}");
    }
    println!(
        "{} phase complete{}",
        parsed.name(),
        if ctx.dry_run { " (dry run)" } else { "" }
    );
    Ok(0)
}

fn bt_autosuspend(action: EnableDisable, ctx: &Context_) -> Result<i32> {
    if !ctx.dry_run && !dream_core::system::is_root() {
        anyhow::bail!(
            "run as root: sudo dream bt-autosuspend {}",
            match action {
                EnableDisable::Enable => "enable",
                EnableDisable::Disable => "disable",
            }
        );
    }
    match action {
        EnableDisable::Enable => {
            let path = dream_core::system::install_bt_rule(Path::new("/"), ctx.dry_run)?;
            println!("installed {}", path.display());
        }
        EnableDisable::Disable => {
            dream_core::system::remove_bt_rule(Path::new("/"))?;
            println!("removed Bluetooth autosuspend rule");
        }
    }
    Ok(0)
}

fn fix_login(ctx: &Context_) -> Result<i32> {
    if !ctx.dry_run && !dream_core::system::is_root() {
        anyhow::bail!("run as root: sudo dream fix-login");
    }
    let changed = dream_core::system::fix_login(Path::new("/"), ctx.dry_run)?;
    println!(
        "{}",
        if changed {
            "display-manager alias created"
        } else {
            "display-manager alias already present"
        }
    );
    Ok(0)
}

fn lock_screen(action: LockScreenAction, ctx: &Context_) -> Result<i32> {
    let compat = ctx.compat();
    match action {
        LockScreenAction::Build => {
            let binary = dream_core::lockscreen::build(
                &ctx.paths,
                &compat,
                &ctx.repo,
                &ctx.runner,
                ctx.dry_run,
            )?;
            println!("built {}", binary.display());
            Ok(0)
        }
        LockScreenAction::Install { binary } => {
            let binary = binary.unwrap_or_else(|| {
                dream_core::lockscreen::cache_source(&ctx.paths)
                    .join("target/release/cosmic-greeter")
            });
            let commit = dream_core::lockscreen::installed_source_commit(&compat)?;
            let installed = dream_core::lockscreen::install(
                &ctx.paths,
                &binary,
                Path::new("/"),
                &commit,
                ctx.dry_run,
            )?;
            println!("installed {}", installed.display());
            println!(
                "note: the running session keeps the old greeter in memory; log out/in or restart cosmic-greeter before testing the lock screen"
            );
            Ok(0)
        }
        LockScreenAction::Status => {
            let status = dream_core::lockscreen::status(&ctx.paths, &compat, Path::new("/"));
            println!(
                "version:   {}",
                status.version.as_deref().unwrap_or("unknown")
            );
            println!(
                "source:    {}",
                status.source.as_deref().unwrap_or("unknown")
            );
            println!("marker:    {}", status.marker.as_deref().unwrap_or("none"));
            println!(
                "installed: {}",
                status.installed.as_deref().unwrap_or("missing")
            );
            println!(
                "backup:    {}",
                if status.backup { "present" } else { "missing" }
            );
            Ok(0)
        }
        LockScreenAction::Revert => {
            dream_core::lockscreen::revert(&ctx.paths, Path::new("/"), ctx.dry_run)?;
            println!("restored stock cosmic-greeter");
            Ok(0)
        }
    }
}

fn uninstall(ctx: &Context_) -> Result<i32> {
    if !ctx.dry_run {
        let _ = dream_core::services::remove(&ctx.paths, &ctx.runner);
    }
    let manifest = dream_core::manifest::InstallManifest::load(&ctx.paths)?;
    let removed = if ctx.dry_run {
        manifest.files.clone()
    } else {
        let removed = manifest.uninstall(&ctx.paths);
        for dir in [
            ctx.paths.icons().join("DreamOS"),
            ctx.paths.icons().join("DreamOS-Monochrome"),
            ctx.paths.backgrounds(),
            ctx.paths.config_home.join("waycorner"),
        ] {
            if dir.is_dir() {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
        removed
    };
    for path in &removed {
        println!("  {}", path.display());
    }
    println!("removed {} managed file(s)", removed.len());
    Ok(0)
}

pub fn make_context(cli: &crate::cli::Cli) -> Context_ {
    let paths = match &cli.home {
        Some(home) => Paths::rooted(home),
        None => Paths::real(),
    };
    let repo = cli.repo.clone().unwrap_or_else(|| {
        std::env::var_os("DREAM_OS_REPO")
            .map(PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."))
    });
    let env = paths.xdg_env();
    Context_ {
        paths,
        repo,
        runner: SystemRunner::with_env(env),
        dry_run: cli.dry_run,
    }
}

pub fn ensure_repo(ctx: &Context_) -> Result<()> {
    let marker = ctx.repo.join("configs/cosmic/dream-os-dark.ron");
    if !marker.is_file() {
        anyhow::bail!(
            "{} does not look like the Dream OS repo (missing {})",
            ctx.repo.display(),
            marker.display()
        );
    }
    Ok(())
}

fn command_needs_repo(command: &Command) -> bool {
    matches!(
        command,
        Command::Theme {
            action: ThemeAction::Apply
        } | Command::Appearance {
            action: AppearanceAction::Apply | AppearanceAction::DryRun
        } | Command::WindowControls {
            action: WindowControlsAction::Apply
        } | Command::Install { .. }
            | Command::Patches { .. }
            | Command::LockScreen {
                action: LockScreenAction::Build
            }
    )
}

pub fn run_main(cli: crate::cli::Cli) -> Result<i32> {
    let ctx = make_context(&cli);
    if command_needs_repo(&cli.command) {
        ensure_repo(&ctx).context("checking repository root")?;
    }
    run(cli.command, &ctx)
}
