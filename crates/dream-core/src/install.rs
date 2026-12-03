use std::path::Path;

use anyhow::{Context, Result};
use base64::Engine;

use crate::appearance::{self, ApplyOptions};
use crate::atomic::write_if_changed;
use crate::backup;
use crate::compat::Compat;
use crate::paths::Paths;
use crate::process::Runner;
use crate::shortcuts;
use crate::systemd;
use crate::theme::Tokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Theme,
    Identity,
    Desktop,
    Features,
    CrossApp,
    HotCorners,
    Shortcuts,
    Session,
    Icons,
    ActiveWindow,
    All,
}

impl Phase {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "theme" | "01" => Some(Self::Theme),
            "identity" | "02" => Some(Self::Identity),
            "desktop" | "03" => Some(Self::Desktop),
            "features" | "04" => Some(Self::Features),
            "crossapp" | "05" => Some(Self::CrossApp),
            "hotcorners" | "06" => Some(Self::HotCorners),
            "shortcuts" | "07" => Some(Self::Shortcuts),
            "session" | "08" => Some(Self::Session),
            "icons" | "09" => Some(Self::Icons),
            "active-window" => Some(Self::ActiveWindow),
            "all" => Some(Self::All),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Identity => "identity",
            Self::Desktop => "desktop",
            Self::Features => "features",
            Self::CrossApp => "crossapp",
            Self::HotCorners => "hotcorners",
            Self::Shortcuts => "shortcuts",
            Self::Session => "session",
            Self::Icons => "icons",
            Self::ActiveWindow => "active-window",
            Self::All => "all",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct InstallReport {
    pub changed: Vec<String>,
    pub warnings: Vec<String>,
}

impl InstallReport {
    fn changed(&mut self, path: impl Into<String>) {
        self.changed.push(path.into());
    }

    fn warn(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }
}

pub fn install(
    paths: &Paths,
    compat: &Compat,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    phase: Phase,
    dry_run: bool,
) -> Result<InstallReport> {
    let mut report = InstallReport::default();
    let tokens = &tokens.clone().with_font_fallback(runner);
    match phase {
        Phase::Theme => theme(paths, compat, tokens, repo, runner, dry_run, &mut report)?,
        Phase::Identity => identity(paths, tokens, repo, runner, dry_run, &mut report)?,
        Phase::Desktop => desktop(paths, compat, tokens, repo, runner, dry_run, &mut report)?,
        Phase::Features => features(paths, tokens, repo, runner, dry_run, &mut report)?,
        Phase::CrossApp => crossapp(paths, compat, tokens, repo, runner, dry_run, &mut report)?,
        Phase::HotCorners => hotcorners(paths, repo, runner, dry_run, &mut report)?,
        Phase::Shortcuts => shortcuts_phase(paths, dry_run, &mut report)?,
        Phase::Session => session(paths, runner, dry_run, &mut report)?,
        Phase::Icons => icons(paths, tokens, repo, runner, dry_run, &mut report)?,
        Phase::ActiveWindow => {
            active_window(paths, compat, tokens, repo, runner, dry_run, &mut report)?
        }
        Phase::All => {
            theme(paths, compat, tokens, repo, runner, dry_run, &mut report)?;
            identity(paths, tokens, repo, runner, dry_run, &mut report)?;
            desktop(paths, compat, tokens, repo, runner, dry_run, &mut report)?;
            features(paths, tokens, repo, runner, dry_run, &mut report)?;
            crossapp(paths, compat, tokens, repo, runner, dry_run, &mut report)?;
            hotcorners(paths, repo, runner, dry_run, &mut report)?;
            shortcuts_phase(paths, dry_run, &mut report)?;
            session(paths, runner, dry_run, &mut report)?;
            icons(paths, tokens, repo, runner, dry_run, &mut report)?;
            let services = crate::services::install(paths, runner, dry_run)?;
            report.changed.extend(services);
        }
    }
    if !dry_run {
        let mut manifest = crate::manifest::InstallManifest::load(paths)?;
        for change in &report.changed {
            let path = Path::new(change);
            if path.is_file() {
                manifest.record(paths, path);
            }
        }
        manifest.save(paths)?;
    }
    Ok(report)
}

fn active_window(
    paths: &Paths,
    compat: &Compat,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let src = paths.cache_home.join("dream-os/active-window");
    let binary = paths.bin().join("cosmic-ext-applet-active-window");
    let app_id = "com.github.sammyfischer.ActiveWindowApplet";
    if dry_run {
        report.changed(binary.display().to_string());
        report.changed(
            paths
                .applications()
                .join(format!("{app_id}.desktop"))
                .display()
                .to_string(),
        );
        return Ok(());
    }
    for command in ["git", "cargo"] {
        if runner.which(command).is_none() {
            anyhow::bail!("{command} is required for the Active Window applet");
        }
    }
    if !src.join(".git").is_dir() {
        std::fs::create_dir_all(src.parent().unwrap())?;
        crate::process::run_checked(
            runner,
            "git",
            &[
                "clone",
                "--depth",
                "1",
                "https://github.com/sammyfischer/cosmic-ext-applet-active-window",
                src.to_string_lossy().as_ref(),
            ],
        )?;
    } else {
        let _ = runner.run(
            "git",
            &["-C", src.to_string_lossy().as_ref(), "pull", "--ff-only"],
        );
    }
    crate::process::run_checked(
        runner,
        "cargo",
        &[
            "build",
            "--release",
            "--manifest-path",
            src.join("Cargo.toml").to_string_lossy().as_ref(),
        ],
    )?;
    let built = src.join("target/release/cosmic-ext-applet-active-window");
    std::fs::create_dir_all(paths.bin())?;
    std::fs::copy(&built, &binary)?;
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(&binary)?.permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&binary, permissions)?;
    let desktop = src.join("target/xdgen/app.desktop");
    if desktop.is_file() {
        std::fs::create_dir_all(paths.applications())?;
        std::fs::copy(
            &desktop,
            paths.applications().join(format!("{app_id}.desktop")),
        )?;
    }
    let icon = src.join("resources/512x512.png");
    if icon.is_file() {
        let dir = paths.data_home.join("icons/hicolor/512x512/apps");
        std::fs::create_dir_all(&dir)?;
        std::fs::copy(icon, dir.join(format!("{app_id}.png")))?;
    }
    if runner.which("gtk-update-icon-cache").is_some() {
        let _ = runner.run(
            "gtk-update-icon-cache",
            &[
                "-f",
                "-t",
                &paths.data_home.join("icons/hicolor").to_string_lossy(),
            ],
        );
    }
    let result = appearance::apply(
        paths,
        compat,
        tokens,
        repo,
        runner,
        &ApplyOptions {
            dry_run: false,
            skip_backup: true,
            restart_panel: false,
        },
    )?;
    report.changed.extend(result.changed);
    report.warnings.extend(result.warnings);
    report.changed(binary.display().to_string());
    Ok(())
}

fn theme(
    paths: &Paths,
    compat: &Compat,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    if !dry_run && runner.which("cosmic-settings").is_some() {
        let mode = paths
            .cosmic()
            .join("com.system76.CosmicTheme.Mode/v1/is_dark");
        let before = std::fs::read_to_string(&mode).ok();
        tokens.import_themes(runner, repo)?;
        if let Some(before) = before {
            let _ = write_if_changed(&mode, before);
        }
    }
    let changed = tokens.apply_resolved(paths, compat, dry_run)?;
    for path in changed {
        report.changed(path.display().to_string());
    }
    Ok(())
}

fn desktop(
    paths: &Paths,
    compat: &Compat,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let result = appearance::apply(
        paths,
        compat,
        tokens,
        repo,
        runner,
        &ApplyOptions {
            dry_run,
            restart_panel: false,
            ..Default::default()
        },
    )?;
    report.changed.extend(result.changed);
    report.warnings.extend(result.warnings);
    Ok(())
}

fn crossapp(
    paths: &Paths,
    compat: &Compat,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let result = appearance::apply(
        paths,
        compat,
        tokens,
        repo,
        runner,
        &ApplyOptions {
            dry_run,
            skip_backup: true,
            restart_panel: false,
        },
    )?;
    report.changed.extend(result.changed);
    report.warnings.extend(result.warnings);
    let radius =
        std::fs::read_to_string(repo.join("configs/gtk/gtk-radius.css")).unwrap_or_default();
    let controls3 = std::fs::read_to_string(repo.join("configs/gtk/gtk3-window-controls.css"))
        .unwrap_or_default();
    let controls4 = std::fs::read_to_string(repo.join("configs/gtk/gtk4-window-controls.css"))
        .unwrap_or_default();
    for path in crate::gtk::apply(paths, &radius, &controls3, &controls4, dry_run)? {
        report.changed(path);
    }
    let controls = crate::window_controls::apply(paths, compat, repo, runner, dry_run)?;
    report.changed.extend(controls.changed);
    report.warnings.extend(controls.warnings);
    let unit = systemd::service(
        "dream-os-bt-sbc-xq",
        "Dream OS - prefer SBC-XQ on Bluetooth audio devices",
        &format!("{} bt-xq watch", binary(paths)),
        &["pipewire.service", "wireplumber.service"],
    );
    let changed = systemd::install(paths, &[unit], runner, !dry_run, dry_run)?;
    report.changed.extend(changed);
    Ok(())
}

fn identity(
    paths: &Paths,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let backgrounds = paths.backgrounds();
    if !dry_run {
        std::fs::create_dir_all(&backgrounds)?;
        for entry in std::fs::read_dir(repo.join("assets/wallpapers"))?.flatten() {
            let path = entry.path();
            if path.is_file() {
                std::fs::copy(&path, backgrounds.join(entry.file_name()))?;
            }
        }
    }
    report.changed(backgrounds.display().to_string());

    let compat = Compat::detect(paths, runner);
    for mode in ["dark", "light"] {
        let component = compat.background_component(mode);
        let dir = paths
            .cosmic_component(&component)
            .unwrap_or_else(|| paths.cosmic().join(&component).join("v1"));
        let source = backgrounds.join(format!("dream-os-{mode}.png"));
        write_background(&dir, &source, dry_run, report)?;
    }
    let legacy = paths.cosmic().join("com.system76.CosmicBackground/v1");
    write_background(
        &legacy,
        &backgrounds.join("dream-os-dark.png"),
        dry_run,
        report,
    )?;

    if compat.theme_bundles {
        if let Ok(entries) = std::fs::read_dir(paths.cosmic()) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with("com.system76.CosmicThemeBundle.dream-os-") {
                    let mode = if name.ends_with("light") {
                        "light"
                    } else {
                        "dark"
                    };
                    write_background(
                        &entry.path().join("v1"),
                        &backgrounds.join(format!("dream-os-{mode}.png")),
                        dry_run,
                        report,
                    )?;
                }
            }
        }
    }

    // Greeter wallpaper state. Keep the existing output name if one is known.
    let state = paths
        .home
        .join(".local/state/cosmic/com.system76.CosmicBackground/v1/wallpapers");
    let existing = std::fs::read_to_string(&state).unwrap_or_default();
    let output = existing
        .split('"')
        .nth(1)
        .filter(|value| !value.is_empty())
        .unwrap_or("eDP-1");
    let login = format!(
        "[(\"{output}\", Path(\"{}\"))]\n",
        backgrounds.join("dream-os-login.png").display()
    );
    if dry_run {
        report.changed(state.display().to_string());
    } else if write_if_changed(&state, login)? {
        report.changed(state.display().to_string());
    }

    ensure_cursor(paths, tokens, runner, dry_run, report)?;
    cursor(paths, tokens, dry_run, report)?;
    icons(paths, tokens, repo, runner, dry_run, report)?;
    fonts(paths, repo, runner, dry_run, report)?;
    repair_hicolor(paths, runner, dry_run, report)?;
    Ok(())
}

fn write_background(
    dir: &Path,
    source: &Path,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let body = format!(
        "(\n    output: \"all\",\n    source: Path(\"{}\"),\n    filter_by_theme: false,\n    rotation_frequency: 300,\n    transition_duration: 500,\n    filter_method: Lanczos,\n    scaling_mode: Zoom,\n    sampling_method: Alphanumeric,\n)\n",
        source.display()
    );
    for key in ["all", "base"] {
        let path = dir.join(key);
        if dry_run {
            report.changed(path.display().to_string());
        } else if write_if_changed(&path, &body)? {
            report.changed(path.display().to_string());
        }
    }
    let same = dir.join("same-on-all");
    if dry_run {
        report.changed(same.display().to_string());
    } else if write_if_changed(&same, "true\n")? {
        report.changed(same.display().to_string());
    }
    let list = dir.join("backgrounds");
    if !list.exists() {
        if !dry_run {
            write_if_changed(&list, "[]\n")?;
        }
        report.changed(list.display().to_string());
    }
    Ok(())
}

fn ensure_cursor(
    paths: &Paths,
    tokens: &Tokens,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let theme = &tokens.cursor.theme;
    if paths.icons().join(theme).is_dir()
        || paths.home.join(".icons").join(theme).is_dir()
        || Path::new("/usr/share/icons").join(theme).is_dir()
    {
        return Ok(());
    }
    if dry_run {
        report.changed(format!("download cursor theme {theme}"));
        return Ok(());
    }
    if runner.which("curl").is_none() || runner.which("tar").is_none() {
        report.warn(format!("cursor theme {theme} missing; install it manually"));
        return Ok(());
    }
    let work = paths.cache_home.join("dream-os/vimix");
    std::fs::create_dir_all(&work)?;
    let archive = work.join("vimix.tar.gz");
    let _ = runner.run(
        "curl",
        &[
            "-fsSL",
            "-o",
            archive.to_string_lossy().as_ref(),
            "https://github.com/vinceliuice/Vimix-cursors/archive/refs/heads/master.tar.gz",
        ],
    );
    if !archive.is_file() {
        report.warn("could not download Vimix cursors");
        return Ok(());
    }
    let _ = runner.run(
        "tar",
        &[
            "xf",
            archive.to_string_lossy().as_ref(),
            "-C",
            work.to_string_lossy().as_ref(),
        ],
    );
    let src = work.join("Vimix-cursors-master");
    if src.join("install.sh").is_file() {
        let _ = runner.run("bash", &[src.join("install.sh").to_string_lossy().as_ref()]);
    }
    Ok(())
}

fn cursor(paths: &Paths, tokens: &Tokens, dry_run: bool, report: &mut InstallReport) -> Result<()> {
    let theme = &tokens.cursor.theme;
    match crate::cursor::sync(paths, theme, dry_run) {
        Ok(_) => {}
        Err(err) => report.warn(format!("cursor sync: {err:#}")),
    }
    let env = paths.environment_d().join("dream-os.conf");
    let env_body = format!(
        "QT_QPA_PLATFORMTHEME=qt5ct\nXCURSOR_THEME={theme}\nXCURSOR_SIZE={}\nXCURSOR_PATH={}/.icons:{}/icons:/usr/share/icons:/usr/share/pixmaps\nINTEL_DEBUG=noccs\n",
        tokens.cursor.size,
        paths.home.display(),
        paths.data_home.display()
    );
    if dry_run {
        report.changed(env.display().to_string());
    } else if write_if_changed(&env, env_body)? {
        report.changed(env.display().to_string());
    }
    Ok(())
}

fn fonts(
    paths: &Paths,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let fonts = paths.data_home.join("fonts");
    if !dry_run {
        std::fs::create_dir_all(&fonts)?;
        if let Ok(entries) = std::fs::read_dir(repo.join("assets/fonts")) {
            for entry in entries.flatten() {
                let target = fonts.join(entry.file_name());
                if !target.exists() {
                    if entry.path().is_dir() {
                        backup::copy_tree(&entry.path(), &target)?;
                    } else {
                        std::fs::copy(entry.path(), target)?;
                    }
                }
            }
        }
        if runner.which("fc-cache").is_some() {
            let _ = runner.run("fc-cache", &["-f"]);
        }
    }
    report.changed(fonts.display().to_string());
    Ok(())
}

fn repair_hicolor(
    paths: &Paths,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let local = paths.icons().join("hicolor");
    let system = Path::new("/usr/share/icons/hicolor/index.theme");
    let index = local.join("index.theme");
    let Ok(text) = std::fs::read_to_string(&index) else {
        return Ok(());
    };
    if text.contains("[scalable/apps]") || !system.is_file() {
        return Ok(());
    }
    if dry_run {
        report.changed(index.display().to_string());
        return Ok(());
    }
    let mut repaired = std::fs::read_to_string(system)?;
    if local.join("1024x1024/apps").is_dir() && !repaired.contains("[1024x1024/apps]") {
        repaired.push_str("\n[1024x1024/apps]\nSize=1024\nContext=Applications\nType=Fixed\n");
    }
    write_if_changed(&index, &repaired)?;
    if runner.which("gtk-update-icon-cache").is_some() {
        let _ = runner.run(
            "gtk-update-icon-cache",
            &["-f", "-t", &local.to_string_lossy()],
        );
    }
    report.changed(index.display().to_string());
    Ok(())
}

fn icons(
    paths: &Paths,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let destination = paths.icons().join("DreamOS");
    if !dry_run {
        backup::copy_tree(&repo.join("assets/icons/DreamOS"), &destination)?;
    }
    let map = repo.join("configs/icons/cosmic-app-map.tsv");
    if let Ok(text) = std::fs::read_to_string(map) {
        let apps = destination.join("scalable/apps");
        if !dry_run {
            std::fs::create_dir_all(&apps)?;
        }
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split('\t');
            let (Some(app), Some(target)) = (parts.next(), parts.next()) else {
                continue;
            };
            if let Some(source) = crate::icons::find(target, Some("WhiteSur-grey-dark"), None)
                .or_else(|| crate::icons::find(target, None, None))
            {
                let link = apps.join(format!("{app}.svg"));
                if dry_run {
                    report.changed(link.display().to_string());
                } else {
                    let _ = std::fs::remove_file(&link);
                    std::os::unix::fs::symlink(source, link)?;
                }
            } else {
                report.warn(format!("icon not found: {target} for {app}"));
            }
        }
    }
    if !dry_run && runner.which("gtk-update-icon-cache").is_some() {
        let _ = runner.run(
            "gtk-update-icon-cache",
            &["-f", "-t", &destination.to_string_lossy()],
        );
    }
    if let Some(tk) = paths.cosmic_component("com.system76.CosmicTk") {
        let path = tk.join("icon_theme");
        if dry_run {
            report.changed(path.display().to_string());
        } else if write_if_changed(&path, format!("\"{}\"\n", tokens.icon_theme))? {
            report.changed(path.display().to_string());
        }
    }
    Ok(())
}

fn features(
    paths: &Paths,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let applets = [
        "dev.cappsy.CosmicExtAppletLogoMenu",
        "io.github.marcelogomes90.cosmic-ext-applet-status-hub",
        "io.github.DrakRosmann.CosmicExtAppletQuickSettings",
        "io.github.marcelogomes90.cosmic-ext-applet-clip-keep",
        "com.github.codevardhan.caffeine-applet",
        "io.github.cosmic_utils.sysinfo-applet",
        "dev.DBrox.CosmicPrivacyIndicator",
        "com.github.bgub.CosmicExtAppletPomodoro",
    ];
    if runner.which("flatpak").is_some() {
        for applet in applets {
            if dry_run {
                report.changed(format!("flatpak install {applet}"));
                continue;
            }
            let installed = runner
                .run("flatpak", &["info", "--user", applet])
                .map(|output| output.ok())
                .unwrap_or(false);
            if !installed {
                let _ = runner.run("flatpak", &["install", "-y", "--user", "cosmic", applet]);
            }
        }
    } else {
        report.warn("flatpak not found; skipped applets");
    }

    logo_menu(paths, repo, dry_run, report)?;
    quick_settings(paths, dry_run, report)?;
    let gestures = paths.config_home.join("libinput-gestures.conf");
    if !dry_run {
        write_if_changed(
            &gestures,
            "# Dream OS gestures. COSMIC handles 4-finger natively; these add 3-finger.\ngesture swipe up 3 cosmic-workspaces\ngesture swipe down 3 cosmic-workspaces\n",
        )?;
    }
    report.changed(gestures.display().to_string());
    if runner.which("systemctl").is_some() && !dry_run {
        if runner
            .run("systemctl", &["--user", "cat", "mako.service"])
            .map(|output| output.ok())
            .unwrap_or(false)
        {
            let _ = runner.run("systemctl", &["--user", "mask", "--now", "mako.service"]);
            let _ = runner.run("pkill", &["-x", "cosmic-notifications"]);
        }
    }
    // The optional applets were just installed; recompute the panel so they
    // appear on the first run, not only after a second install.
    let panel = appearance::refresh_panel(paths, tokens, dry_run)?;
    report.changed.extend(panel.changed);
    report.warnings.extend(panel.warnings);
    Ok(())
}

fn logo_menu(paths: &Paths, repo: &Path, dry_run: bool, report: &mut InstallReport) -> Result<()> {
    let dir = paths
        .cosmic_component("dev.cappsy.CosmicExtAppletLogoMenu")
        .unwrap_or_else(|| {
            paths
                .config_home
                .join("cosmic/dev.cappsy.CosmicExtAppletLogoMenu/v1")
        });
    let base = dir
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| dir.clone());
    let avatar = Path::new("/var/lib/AccountsService/icons")
        .join(std::env::var("USER").unwrap_or_else(|_| "user".to_string()));
    let logo_path = if avatar.is_file() {
        let svg = base.join("avatar.svg");
        if !dry_run {
            let data = base64::engine::general_purpose::STANDARD.encode(std::fs::read(&avatar)?);
            let body = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"64\" height=\"64\" viewBox=\"0 0 64 64\">\n  <defs><clipPath id=\"avatar\"><circle cx=\"32\" cy=\"32\" r=\"32\"/></clipPath></defs>\n  <image clip-path=\"url(#avatar)\" x=\"0\" y=\"0\" width=\"64\" height=\"64\" preserveAspectRatio=\"xMidYMid slice\" href=\"data:image/png;base64,{data}\"/>\n</svg>\n"
            );
            if write_if_changed(&svg, body)? {
                report.changed(svg.display().to_string());
            }
        }
        svg
    } else {
        let fallback = base.join("dream-os-menu-symbolic.svg");
        if !dry_run {
            let source =
                repo.join("assets/icons/DreamOS/scalable/actions/dream-os-menu-symbolic.svg");
            if source.is_file() {
                std::fs::copy(source, &fallback)?;
                report.changed(fallback.display().to_string());
            }
        }
        fallback
    };
    for (name, value) in [
        ("custom_logo_path", format!("\"{}\"\n", logo_path.display())),
        ("logo", "\"Cosmic (Symbolic)\"\n".to_string()),
        ("custom_logo_active", "true\n".to_string()),
    ] {
        let path = dir.join(name);
        if dry_run {
            report.changed(path.display().to_string());
        } else if write_if_changed(&path, value)? {
            report.changed(path.display().to_string());
        }
    }
    let menu = dir.join("menu_items");
    if !menu.exists() {
        let body = "(\n    items: [\n        (item_type: LaunchAction, label: Some(\"About This Computer\"), command: Some(\"cosmic-settings about\")),\n        (item_type: LaunchAction, label: Some(\"System Settings\"), command: Some(\"cosmic-settings\")),\n        (item_type: Divider, label: None, command: None),\n        (item_type: PowerAction, label: Some(\"Suspend\"), command: Some(\"Suspend\")),\n        (item_type: PowerAction, label: Some(\"Restart\"), command: Some(\"Restart\")),\n        (item_type: PowerAction, label: Some(\"Shut Down\"), command: Some(\"Shutdown\")),\n        (item_type: Divider, label: None, command: None),\n        (item_type: PowerAction, label: Some(\"Lock Screen\"), command: Some(\"Lock\")),\n        (item_type: PowerAction, label: Some(\"Log Out\"), command: Some(\"Logout\")),\n    ],\n)\n";
        if !dry_run {
            write_if_changed(&menu, body)?;
        }
        report.changed(menu.display().to_string());
    }
    Ok(())
}

fn quick_settings(paths: &Paths, dry_run: bool, report: &mut InstallReport) -> Result<()> {
    let dir = paths
        .cosmic_component("io.github.DrakRosmann.CosmicExtAppletQuickSettings")
        .unwrap_or_else(|| {
            paths
                .config_home
                .join("cosmic/io.github.DrakRosmann.CosmicExtAppletQuickSettings/v1")
        });
    for (name, value) in [
        (
            "tiles",
            "[\"wifi\", \"bluetooth\", \"dark-mode\", \"do-not-disturb\", \"microphone\"]\n",
        ),
        ("show_battery_percentage", "true\n"),
        ("bar_spacing", "\"small\"\n"),
        ("panel_icon_size", "\"medium\"\n"),
        ("hide_active_tiles", "true\n"),
        ("hidden_panel_icons", "[]\n"),
    ] {
        let path = dir.join(name);
        if dry_run {
            report.changed(path.display().to_string());
        } else if write_if_changed(&path, value)? {
            report.changed(path.display().to_string());
        }
    }
    Ok(())
}

fn hotcorners(
    paths: &Paths,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let binary = paths.bin().join("waycorner");
    if !binary.exists() && !dry_run {
        if runner.which("curl").is_some() {
            std::fs::create_dir_all(paths.bin())?;
            let _ = runner.run(
                "curl",
                &[
                    "-fsSL",
                    "-o",
                    &binary.to_string_lossy(),
                    "https://github.com/AndreasBackx/waycorner/releases/download/0.2.3/waycorner",
                ],
            );
            if binary.exists() {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&binary)?.permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(&binary, perms)?;
            }
        } else {
            report.warn("waycorner missing and curl unavailable");
        }
    }
    let config = paths.config_home.join("waycorner/config.toml");
    let body = "[workspaces]\nenter_command = [\"cosmic-workspaces\"]\nlocations = [\"top_left\"]\nsize = 10\ntimeout_ms = 250\ncolor = \"#FF4C8DFF\"\n\n[launcher]\nenter_command = [\"cosmic-app-library\"]\nlocations = [\"bottom_right\"]\nsize = 10\ntimeout_ms = 250\ncolor = \"#FF4C8DFF\"\n\n[lock]\nenter_command = [\"loginctl\", \"lock-session\"]\nlocations = [\"bottom_left\"]\nsize = 10\ntimeout_ms = 250\ncolor = \"#FF4C8DFF\"\n";
    if dry_run {
        report.changed(config.display().to_string());
    } else if write_if_changed(&config, body)? {
        report.changed(config.display().to_string());
    }
    let autostart = paths.autostart().join("waycorner.desktop");
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nName=Waycorner (Dream OS hot corners)\nExec={}\nOnlyShowIn=COSMIC;\nX-GNOME-Autostart-enabled=true\n",
        binary.display()
    );
    if dry_run {
        report.changed(autostart.display().to_string());
    } else if write_if_changed(&autostart, desktop)? {
        report.changed(autostart.display().to_string());
    }
    let _ = repo;
    Ok(())
}

fn shortcuts_phase(paths: &Paths, dry_run: bool, report: &mut InstallReport) -> Result<()> {
    let dir = paths
        .cosmic_component("com.system76.CosmicSettings.Shortcuts")
        .unwrap_or_else(|| {
            paths
                .cosmic()
                .join("com.system76.CosmicSettings.Shortcuts/v1")
        });
    let path = dir.join("custom");
    let existing = std::fs::read_to_string(&path).unwrap_or_else(|_| "{\n}\n".to_string());
    let managed = managed_shortcuts(paths);
    let merged = shortcuts::merge_managed(&existing, &managed);
    ron::from_str::<ron::Value>(&merged)
        .context("generated shortcuts are not valid RON; refusing to write")?;
    if dry_run {
        report.changed(path.display().to_string());
    } else if write_if_changed(&path, merged)? {
        report.changed(path.display().to_string());
    }
    Ok(())
}

fn managed_shortcuts(paths: &Paths) -> Vec<String> {
    let home = paths.home.display();
    let entries = [
        (
            "modifiers: [Super, Alt], key: \"Escape\"",
            "Terminate",
            "Terminate app",
        ),
        (
            "modifiers: [Super, Shift], key: \"Escape\"",
            "System(LogOut)",
            "Log out",
        ),
        (
            "modifiers: [Super], key: \"Escape\"",
            "System(LockScreen)",
            "Lock screen",
        ),
        (
            "modifiers: [Super], key: \"l\"",
            "System(LockScreen)",
            "Lock screen",
        ),
        (
            "modifiers: [Super, Ctrl], key: \"q\"",
            "System(LockScreen)",
            "Lock screen",
        ),
        ("modifiers: [Super], key: \"q\"", "Close", "Close window"),
        ("modifiers: [Alt], key: \"F4\"", "Close", "Close window"),
        (
            "modifiers: [Super], key: \"Left\"",
            "Focus(Left)",
            "Focus left",
        ),
        (
            "modifiers: [Super], key: \"Right\"",
            "Focus(Right)",
            "Focus right",
        ),
        ("modifiers: [Super], key: \"Up\"", "Focus(Up)", "Focus up"),
        (
            "modifiers: [Super], key: \"Down\"",
            "Focus(Down)",
            "Focus down",
        ),
        (
            "modifiers: [Super, Shift], key: \"Left\"",
            "Move(Left)",
            "Move left",
        ),
        (
            "modifiers: [Super, Shift], key: \"Right\"",
            "Move(Right)",
            "Move right",
        ),
        (
            "modifiers: [Super, Shift], key: \"Up\"",
            "Move(Up)",
            "Move up",
        ),
        (
            "modifiers: [Super, Shift], key: \"Down\"",
            "Move(Down)",
            "Move down",
        ),
        (
            "modifiers: [Super], key: \"1\"",
            "Workspace(1)",
            "Workspace 1",
        ),
        (
            "modifiers: [Super], key: \"2\"",
            "Workspace(2)",
            "Workspace 2",
        ),
        (
            "modifiers: [Super], key: \"3\"",
            "Workspace(3)",
            "Workspace 3",
        ),
        (
            "modifiers: [Super], key: \"4\"",
            "Workspace(4)",
            "Workspace 4",
        ),
        (
            "modifiers: [Super], key: \"5\"",
            "Workspace(5)",
            "Workspace 5",
        ),
        (
            "modifiers: [Super], key: \"6\"",
            "Workspace(6)",
            "Workspace 6",
        ),
        (
            "modifiers: [Super], key: \"7\"",
            "Workspace(7)",
            "Workspace 7",
        ),
        (
            "modifiers: [Super], key: \"8\"",
            "Workspace(8)",
            "Workspace 8",
        ),
        (
            "modifiers: [Super], key: \"9\"",
            "Workspace(9)",
            "Workspace 9",
        ),
        (
            "modifiers: [Super], key: \"0\"",
            "LastWorkspace",
            "Last workspace",
        ),
        (
            "modifiers: [Super, Shift], key: \"1\"",
            "MoveToWorkspace(1)",
            "Move to workspace 1",
        ),
        (
            "modifiers: [Super, Shift], key: \"2\"",
            "MoveToWorkspace(2)",
            "Move to workspace 2",
        ),
        (
            "modifiers: [Super, Shift], key: \"3\"",
            "MoveToWorkspace(3)",
            "Move to workspace 3",
        ),
        (
            "modifiers: [Super, Shift], key: \"4\"",
            "MoveToWorkspace(4)",
            "Move to workspace 4",
        ),
        (
            "modifiers: [Super, Shift], key: \"5\"",
            "MoveToWorkspace(5)",
            "Move to workspace 5",
        ),
        (
            "modifiers: [Super, Shift], key: \"6\"",
            "MoveToWorkspace(6)",
            "Move to workspace 6",
        ),
        (
            "modifiers: [Super, Shift], key: \"7\"",
            "MoveToWorkspace(7)",
            "Move to workspace 7",
        ),
        (
            "modifiers: [Super, Shift], key: \"8\"",
            "MoveToWorkspace(8)",
            "Move to workspace 8",
        ),
        (
            "modifiers: [Super, Shift], key: \"9\"",
            "MoveToWorkspace(9)",
            "Move to workspace 9",
        ),
        (
            "modifiers: [Super, Shift], key: \"0\"",
            "MoveToLastWorkspace",
            "Move to last workspace",
        ),
        (
            "modifiers: [Super, Ctrl], key: \"Left\"",
            "PreviousWorkspace",
            "Previous workspace",
        ),
        (
            "modifiers: [Super, Ctrl], key: \"Right\"",
            "NextWorkspace",
            "Next workspace",
        ),
        (
            "modifiers: [Super], key: \"o\"",
            "ToggleOrientation",
            "Toggle orientation",
        ),
        (
            "modifiers: [Super], key: \"s\"",
            "ToggleStacking",
            "Toggle stacking",
        ),
        (
            "modifiers: [Super], key: \"y\"",
            "ToggleTiling",
            "Toggle tiling",
        ),
        (
            "modifiers: [Super], key: \"g\"",
            "ToggleWindowFloating",
            "Toggle floating",
        ),
        (
            "modifiers: [Super], key: \"x\"",
            "SwapWindow",
            "Swap window",
        ),
        (
            "modifiers: [Super, Shift], key: \"p\"",
            "ToggleSticky",
            "Sticky window",
        ),
        ("modifiers: [Super], key: \"m\"", "Maximize", "Maximize"),
        (
            "modifiers: [Super], key: \"F11\"",
            "Fullscreen",
            "Fullscreen",
        ),
        (
            "modifiers: [Super], key: \"r\"",
            "Resizing(Outwards)",
            "Resize outward",
        ),
        (
            "modifiers: [Super, Shift], key: \"r\"",
            "Resizing(Inwards)",
            "Resize inward",
        ),
        (
            "modifiers: [Super], key: \"a\"",
            "System(AppLibrary)",
            "App library",
        ),
        (
            "modifiers: [Super], key: \"w\"",
            "System(WorkspaceOverview)",
            "Workspace overview",
        ),
        (
            "modifiers: [Ctrl], key: \"Up\"",
            "System(WorkspaceOverview)",
            "Workspace overview",
        ),
        (
            "modifiers: [Super], key: \"slash\"",
            "System(Launcher)",
            "Launcher",
        ),
        ("modifiers: [Super]", "System(Launcher)", "Launcher"),
        (
            "modifiers: [Alt], key: \"Tab\"",
            "System(WindowSwitcher)",
            "Window switcher",
        ),
        (
            "modifiers: [Alt, Shift], key: \"Tab\"",
            "System(WindowSwitcherPrevious)",
            "Previous window",
        ),
        (
            "modifiers: [Super], key: \"Tab\"",
            "System(WindowSwitcher)",
            "Window switcher",
        ),
        (
            "modifiers: [Super, Shift], key: \"Tab\"",
            "System(WindowSwitcherPrevious)",
            "Previous window",
        ),
        (
            "modifiers: [Super], key: \"b\"",
            "System(WebBrowser)",
            "Browser",
        ),
        (
            "modifiers: [Super], key: \"f\"",
            "System(HomeFolder)",
            "Home folder",
        ),
        (
            "modifiers: [Super], key: \"t\"",
            "System(Terminal)",
            "Terminal",
        ),
        (
            "modifiers: [Super], key: \"space\"",
            "System(Launcher)",
            "Launcher",
        ),
        (
            "modifiers: [Ctrl], key: \"space\"",
            "System(InputSourceSwitch)",
            "Input source",
        ),
        (
            "modifiers: [Super], key: \"v\"",
            "Spawn(\"flatpak run io.github.marcelogomes90.cosmic-ext-applet-clip-keep --toggle\")",
            "Clipboard history",
        ),
        (
            "modifiers: [Alt], key: \"space\"",
            "Spawn(\"HEX_TOGGLE\")",
            "Hex dictation (toggle)",
        ),
        (
            "modifiers: [], key: \"Print\"",
            "Spawn(\"COSMICSHOT region\")",
            "Screenshot + annotate",
        ),
        (
            "modifiers: [Super, Shift], key: \"s\"",
            "Spawn(\"COSMICSHOT region\")",
            "Screenshot + annotate",
        ),
        (
            "modifiers: [Super, Shift, Alt], key: \"r\"",
            "Spawn(\"COSMICSHOT record --target screen\")",
            "Record screen",
        ),
        (
            "modifiers: [], key: \"XF86AudioRaiseVolume\"",
            "System(VolumeRaise)",
            "Volume up",
        ),
        (
            "modifiers: [], key: \"XF86AudioLowerVolume\"",
            "System(VolumeLower)",
            "Volume down",
        ),
        (
            "modifiers: [], key: \"XF86AudioMute\"",
            "System(Mute)",
            "Mute",
        ),
        (
            "modifiers: [], key: \"XF86AudioMicMute\"",
            "System(MuteMic)",
            "Mute microphone",
        ),
        (
            "modifiers: [], key: \"XF86MonBrightnessUp\"",
            "System(BrightnessUp)",
            "Brightness up",
        ),
        (
            "modifiers: [], key: \"XF86MonBrightnessDown\"",
            "System(BrightnessDown)",
            "Brightness down",
        ),
        (
            "modifiers: [], key: \"XF86AudioPlay\"",
            "System(PlayPause)",
            "Play/pause",
        ),
        (
            "modifiers: [], key: \"XF86AudioPrev\"",
            "System(PlayPrev)",
            "Previous track",
        ),
        (
            "modifiers: [], key: \"XF86AudioNext\"",
            "System(PlayNext)",
            "Next track",
        ),
        (
            "modifiers: [], key: \"XF86PowerOff\"",
            "System(PowerOff)",
            "Power menu",
        ),
    ];
    let mut lines = Vec::new();
    for (key, action, description) in entries {
        let action = action
            .replace(
                "HEX_TOGGLE",
                &format!("{home}/.local/bin/hex-dictation-toggle"),
            )
            .replace("COSMICSHOT", &format!("{home}/.local/bin/cosmicshot"));
        lines.push(shortcuts::binding(key, &action, description));
    }
    lines
}

fn session(
    paths: &Paths,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut InstallReport,
) -> Result<()> {
    let exe = binary(paths);
    let save = systemd::oneshot(
        "dream-os-session-save",
        "Dream OS - snapshot running apps",
        &format!("{exe} session save"),
        &["graphical-session.target"],
    );
    let timer = systemd::timer(
        "dream-os-session-save",
        "Dream OS - periodically snapshot the session",
        "dream-os-session-save.service",
        5,
    );
    let changed = systemd::install(paths, &[save, timer], runner, !dry_run, dry_run)?;
    report.changed.extend(changed);

    let autostart = paths.autostart().join("dream-os-session.desktop");
    let body = format!(
        "[Desktop Entry]\nType=Application\nName=Dream OS Session Restore\nComment=Reopen your apps after login\nExec={exe} session restore\nOnlyShowIn=COSMIC;\nX-GNOME-Autostart-enabled=true\n"
    );
    if dry_run {
        report.changed(autostart.display().to_string());
    } else if write_if_changed(&autostart, body)? {
        report.changed(autostart.display().to_string());
    }
    Ok(())
}

fn binary(paths: &Paths) -> String {
    let installed = paths.bin().join("dream");
    if installed.is_file() {
        return installed.display().to_string();
    }
    std::env::current_exe()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "dream".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compat::Compat;
    use crate::process::FakeRunner;
    use std::path::PathBuf;

    fn setup() -> (tempfile::TempDir, Paths, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let repo = tmp.path().join("repo");
        std::fs::create_dir_all(
            paths
                .cosmic()
                .join("com.system76.CosmicSettings.Shortcuts/v1"),
        )
        .unwrap();
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicBackground.Dark/v1"))
            .unwrap();
        std::fs::create_dir_all(
            paths
                .cosmic()
                .join("com.system76.CosmicBackground.Light/v1"),
        )
        .unwrap();
        std::fs::create_dir_all(repo.join("assets/wallpapers")).unwrap();
        std::fs::write(repo.join("assets/wallpapers/dark.png"), "x").unwrap();
        std::fs::create_dir_all(repo.join("assets/icons/DreamOS/scalable/actions")).unwrap();
        std::fs::write(
            repo.join("assets/icons/DreamOS/index.theme"),
            "[Icon Theme]\nName=DreamOS\n",
        )
        .unwrap();
        std::fs::write(
            repo.join("assets/icons/DreamOS/scalable/actions/icon.svg"),
            "<svg/>",
        )
        .unwrap();
        std::fs::create_dir_all(repo.join("configs/icons")).unwrap();
        std::fs::write(repo.join("configs/icons/cosmic-app-map.tsv"), "").unwrap();
        (tmp, paths, repo)
    }

    #[test]
    fn identity_writes_wallpapers_and_background_config() {
        let (_tmp, paths, repo) = setup();
        let _compat = Compat::detect(&paths, &FakeRunner::new());
        let mut report = InstallReport::default();
        identity(
            &paths,
            &Tokens::default(),
            &repo,
            &FakeRunner::new(),
            false,
            &mut report,
        )
        .unwrap();
        assert!(paths.backgrounds().join("dark.png").is_file());
        let bg = paths
            .cosmic()
            .join("com.system76.CosmicBackground.Dark/v1/all");
        assert!(bg.is_file());
        assert!(std::fs::read_to_string(bg).unwrap().contains("dark.png"));
    }

    #[test]
    fn shortcuts_merge_into_a_valid_map() {
        let (_tmp, paths, _repo) = setup();
        let path = paths
            .cosmic()
            .join("com.system76.CosmicSettings.Shortcuts/v1/custom");
        std::fs::write(
            &path,
            "{\n    (modifiers: [Super], key: \"k\"): Spawn(\"keep\"),\n}\n",
        )
        .unwrap();
        let mut report = InstallReport::default();
        shortcuts_phase(&paths, false, &mut report).unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains("keep"));
        assert!(text.contains(">>> dream-os-managed"));
        assert!(ron::from_str::<ron::Value>(&text).is_ok());
    }

    #[test]
    fn session_installs_units_and_autostart() {
        let (_tmp, paths, _repo) = setup();
        let mut report = InstallReport::default();
        session(&paths, &FakeRunner::new(), false, &mut report).unwrap();
        assert!(
            paths
                .units()
                .join("dream-os-session-save.service")
                .is_file()
        );
        assert!(paths.units().join("dream-os-session-save.timer").is_file());
        assert!(paths.autostart().join("dream-os-session.desktop").is_file());
    }
}
