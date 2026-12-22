use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::atomic::{remove_path_if_exists, write_if_changed};
use crate::backup;
use crate::compat::Compat;
use crate::gtk;
use crate::panel::{self, PanelLayout};
use crate::paths::Paths;
use crate::process::{Runner, run_optional};
use crate::theme::Tokens;

pub const RADIUS_CSS: &str = include_str!("../../../configs/gtk/gtk-radius.css");
pub const CONTROLS_GTK3_CSS: &str = include_str!("../../../configs/gtk/gtk3-window-controls.css");
pub const CONTROLS_GTK4_CSS: &str = include_str!("../../../configs/gtk/gtk4-window-controls.css");

#[derive(Clone, Debug, Default)]
pub struct ApplyOptions {
    pub dry_run: bool,
    pub skip_backup: bool,
    pub restart_panel: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ApplyReport {
    pub changed: Vec<String>,
    pub warnings: Vec<String>,
    pub backup: Option<PathBuf>,
}

impl ApplyReport {
    pub fn changed(&mut self, path: impl Into<String>) {
        self.changed.push(path.into());
    }

    pub fn warn(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }
}

pub fn apply(
    paths: &Paths,
    compat: &Compat,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    options: &ApplyOptions,
) -> Result<ApplyReport> {
    let mut report = ApplyReport::default();

    if !options.skip_backup && !options.dry_run {
        let sources = backup_sources(paths, compat);
        let set = backup::create(paths, &sources)?;
        report.backup = Some(set.dir);
    }

    if !options.dry_run {
        let mode_file = paths
            .cosmic_component("com.system76.CosmicTheme.Mode")
            .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTheme.Mode/v1"))
            .join("is_dark");
        let before = std::fs::read_to_string(&mode_file).ok();
        if runner.which("cosmic-settings").is_some() {
            tokens.import_themes(runner, repo)?;
        } else {
            report.warn("cosmic-settings not found; skipped theme import");
        }
        if let Some(before) = before {
            if std::fs::read_to_string(&mode_file).ok().as_deref() != Some(&before) {
                write_if_changed(&mode_file, before)?;
            }
        }
    }

    // Re-apply the resolved font/icon/radius fields after the import; an
    // import rewrites them from the shipped seed file.
    for path in tokens.apply_resolved(paths, compat, options.dry_run)? {
        report.changed(path.display().to_string());
    }

    apply_panel(paths, tokens, &mut report, options)?;
    apply_comp(paths, &mut report, options)?;
    apply_gtk(paths, tokens, repo, runner, &mut report, options)?;
    apply_icons(paths, tokens, repo, runner, &mut report, options)?;
    apply_cursor(paths, tokens, repo, runner, &mut report, options)?;
    apply_app_theme_prefs(paths, &mut report, options)?;

    if options.restart_panel && !options.dry_run {
        let _ = run_optional(runner, "pkill", &["-x", "cosmic-panel"]);
        let _ = run_optional(runner, "pkill", &["-f", "^cosmic-app-library$"]);
    }

    Ok(report)
}

fn backup_sources(paths: &Paths, compat: &Compat) -> Vec<(&'static str, PathBuf)> {
    vec![
        (
            "panel",
            compat
                .component_dir("com.system76.CosmicPanel.Panel")
                .or_else(|| paths.cosmic_component("com.system76.CosmicPanel.Panel"))
                .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicPanel.Panel/v1")),
        ),
        (
            "dock",
            compat
                .component_dir("com.system76.CosmicPanel.Dock")
                .or_else(|| paths.cosmic_component("com.system76.CosmicPanel.Dock"))
                .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicPanel.Dock/v1")),
        ),
        (
            "cosmic-tk",
            compat
                .component_dir("com.system76.CosmicTk")
                .or_else(|| paths.cosmic_component("com.system76.CosmicTk"))
                .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTk/v1")),
        ),
        (
            "shortcuts",
            compat
                .component_dir("com.system76.CosmicSettings.Shortcuts")
                .or_else(|| paths.cosmic_component("com.system76.CosmicSettings.Shortcuts"))
                .unwrap_or_else(|| {
                    paths
                        .cosmic()
                        .join("com.system76.CosmicSettings.Shortcuts/v1")
                }),
        ),
        ("gtk-3.0", paths.gtk(3)),
        ("gtk-4.0", paths.gtk(4)),
        ("qt5ct", paths.config_home.join("qt5ct")),
        ("qt6ct", paths.config_home.join("qt6ct")),
        (
            "zapzap",
            paths.home.join(".var/app/com.rtosta.zapzap/config/ZapZap"),
        ),
        ("waycorner", paths.config_home.join("waycorner")),
        ("DreamOS-icons", paths.icons().join("DreamOS")),
        ("icons-default", paths.home.join(".icons/default")),
        (
            "environment.d.conf",
            paths.environment_d().join("dream-os.conf"),
        ),
        (
            "corner-radii-dark",
            dark_dir(paths, compat).join("corner_radii"),
        ),
        (
            "corner-radii-light",
            light_dir(paths, compat).join("corner_radii"),
        ),
        (
            "appearance_settings",
            compat
                .component_dir("com.system76.CosmicComp")
                .or_else(|| paths.cosmic_component("com.system76.CosmicComp"))
                .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicComp/v1"))
                .join("appearance_settings"),
        ),
    ]
}

fn dark_dir(paths: &Paths, compat: &Compat) -> PathBuf {
    compat
        .component_dir("com.system76.CosmicTheme.Dark")
        .or_else(|| paths.cosmic_component("com.system76.CosmicTheme.Dark"))
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTheme.Dark/v2"))
}

fn light_dir(paths: &Paths, compat: &Compat) -> PathBuf {
    compat
        .component_dir("com.system76.CosmicTheme.Light")
        .or_else(|| paths.cosmic_component("com.system76.CosmicTheme.Light"))
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTheme.Light/v2"))
}

pub fn applet_available(paths: &Paths, id: &str) -> bool {
    if id.starts_with("com.system76.") {
        return true;
    }
    let file = format!("{id}.desktop");
    [
        paths.applications().join(&file),
        paths
            .home
            .join(".local/share/flatpak/exports/share/applications")
            .join(&file),
        Path::new("/var/lib/flatpak/exports/share/applications").join(&file),
        Path::new("/usr/share/applications").join(&file),
    ]
    .iter()
    .any(|path| path.is_file())
}

pub fn desired_panel(paths: &Paths) -> PanelLayout {
    let status = if applet_available(
        paths,
        "io.github.marcelogomes90.cosmic-ext-applet-status-hub",
    ) {
        "io.github.marcelogomes90.cosmic-ext-applet-status-hub"
    } else {
        "com.system76.CosmicAppletStatusArea"
    };
    let clip = applet_available(
        paths,
        "io.github.marcelogomes90.cosmic-ext-applet-clip-keep",
    );
    let quick = applet_available(paths, "io.github.DrakRosmann.CosmicExtAppletQuickSettings");

    let mut left = vec!["dev.cappsy.CosmicExtAppletLogoMenu".to_string()];
    if applet_available(paths, "com.github.sammyfischer.ActiveWindowApplet") {
        left.push("com.github.sammyfischer.ActiveWindowApplet".to_string());
    }

    PanelLayout {
        left,
        right: panel::desired_right(status, clip, quick),
    }
}

fn apply_panel(
    paths: &Paths,
    tokens: &Tokens,
    report: &mut ApplyReport,
    options: &ApplyOptions,
) -> Result<()> {
    let panel_dir = paths
        .cosmic_component("com.system76.CosmicPanel.Panel")
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicPanel.Panel/v1"));
    let dock_dir = paths
        .cosmic_component("com.system76.CosmicPanel.Dock")
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicPanel.Dock/v1"));
    if !options.dry_run {
        std::fs::create_dir_all(&panel_dir)?;
        std::fs::create_dir_all(&dock_dir)?;
    }

    let desired = desired_panel(paths);
    let existing = std::fs::read_to_string(panel_dir.join("plugins_wings"))
        .ok()
        .and_then(|text| PanelLayout::parse(&text));
    let merged = PanelLayout::merge(existing.as_ref(), &desired, |id| {
        applet_available(paths, id)
    });
    write_key(
        &panel_dir,
        "plugins_wings",
        &merged.render()?,
        report,
        options,
    )?;

    for (key, value) in [
        ("anchor", "Top\n".to_string()),
        ("anchor_gap", "false\n".to_string()),
        ("autohide", "Never\n".to_string()),
        ("background", "ThemeDefault\n".to_string()),
        ("border_radius_override", "Some(0)\n".to_string()),
        ("border_width", "0.0\n".to_string()),
        ("expand_to_edges", "true\n".to_string()),
        ("exclusive_zone", "true\n".to_string()),
        ("keep_style_on_maximize", "true\n".to_string()),
        ("keyboard_interactivity", "OnDemand\n".to_string()),
        ("layer", "Top\n".to_string()),
        ("margin", "0\n".to_string()),
        ("name", "\"Panel\"\n".to_string()),
        ("opacity", format!("{}\n", tokens.panel.opacity)),
        ("output", "All\n".to_string()),
        ("padding_override", "Some(0)\n".to_string()),
        ("padding_overlap", "0.5\n".to_string()),
        ("autohover_delay_ms", "Some(500)\n".to_string()),
        ("plugins_center", "None\n".to_string()),
        ("size", format!("{}\n", tokens.panel.size)),
        ("size_center", "None\n".to_string()),
        ("size_wings", "None\n".to_string()),
        ("spacing", "4\n".to_string()),
        (
            "autohide_behavior",
            "(wait_time: 1000, transition_time: 200, handle_size: 4, unhide_delay: 200)\n"
                .to_string(),
        ),
    ] {
        write_key(&panel_dir, key, &value, report, options)?;
    }
    for legacy in ["border_radius", "padding"] {
        remove_key(&panel_dir, legacy, report, options)?;
    }

    for (key, value) in [
        ("anchor", "Bottom\n".to_string()),
        ("anchor_gap", "true\n".to_string()),
        ("autohide", "Always\n".to_string()),
        ("background", "ThemeDefault\n".to_string()),
        (
            "border_radius_override",
            format!("Some({})\n", tokens.dock.radius),
        ),
        ("border_width", "0.0\n".to_string()),
        ("expand_to_edges", "false\n".to_string()),
        ("exclusive_zone", "false\n".to_string()),
        ("keep_style_on_maximize", "false\n".to_string()),
        ("keyboard_interactivity", "OnDemand\n".to_string()),
        ("layer", "Top\n".to_string()),
        ("margin", format!("{}\n", tokens.dock.margin)),
        ("name", "\"Dock\"\n".to_string()),
        ("opacity", format!("{}\n", tokens.dock.opacity)),
        ("output", "All\n".to_string()),
        (
            "padding_override",
            format!("Some({})\n", tokens.dock.padding),
        ),
        ("padding_overlap", "0.5\n".to_string()),
        ("autohover_delay_ms", "Some(500)\n".to_string()),
        ("plugins_wings", "None\n".to_string()),
        ("size", format!("{}\n", tokens.dock.size)),
        ("size_center", "None\n".to_string()),
        ("size_wings", "None\n".to_string()),
        ("spacing", format!("{}\n", tokens.dock.spacing)),
        (
            "plugins_center",
            "Some([\"com.system76.CosmicPanelAppButton\", \"com.system76.CosmicAppList\", \"com.system76.CosmicAppletMinimize\"])\n".to_string(),
        ),
        (
            "autohide_behavior",
            format!(
                "(wait_time: 350, transition_time: 200, handle_size: {}, unhide_delay: 0)\n",
                tokens.dock_handle(paths)
            ),
        ),
    ] {
        write_key(&dock_dir, key, &value, report, options)?;
    }
    for legacy in ["border_radius", "padding"] {
        remove_key(&dock_dir, legacy, report, options)?;
    }
    Ok(())
}

fn apply_comp(paths: &Paths, report: &mut ApplyReport, options: &ApplyOptions) -> Result<()> {
    let dir = paths
        .cosmic_component("com.system76.CosmicComp")
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicComp/v1"));
    write_key(
        &dir,
        "appearance_settings",
        "(clip_floating_windows: true, clip_tiled_windows: true, shadow_tiled_windows: false)\n",
        report,
        options,
    )
}

fn apply_gtk(
    paths: &Paths,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    report: &mut ApplyReport,
    options: &ApplyOptions,
) -> Result<()> {
    let icon = tokens.icon_theme.clone();
    let cursor = tokens.cursor.theme.clone();
    let gtk_theme = gtk_theme_name(is_dark(paths));
    for major in [3, 4] {
        let dir = paths.gtk(major);
        let settings = format!(
            "[Settings]\ngtk-font-name={} {}\ngtk-cursor-theme-name={}\ngtk-icon-theme-name={}\ngtk-theme-name={}\n",
            tokens.fonts.ui_family,
            tokens.fonts.ui_size,
            cursor,
            icon,
            if is_dark(paths) {
                "adw-gtk3-dark"
            } else {
                "adw-gtk3"
            }
        );
        let path = dir.join("settings.ini");
        if options.dry_run {
            report.changed(path.display().to_string());
        } else if write_if_changed(&path, settings)? {
            report.changed(path.display().to_string());
        }
    }

    if !options.dry_run {
        for (key, value) in [
            (
                "font-name",
                format!("{} {}", tokens.fonts.ui_family, tokens.fonts.ui_size),
            ),
            (
                "monospace-font-name",
                format!("{} {}", tokens.fonts.mono_family, tokens.fonts.mono_size),
            ),
            ("icon-theme", icon.clone()),
            ("cursor-theme", cursor.clone()),
            ("cursor-size", tokens.cursor.size.to_string()),
            ("gtk-theme", gtk_theme.to_string()),
            (
                "color-scheme",
                if is_dark(paths) {
                    "prefer-dark".to_string()
                } else {
                    "prefer-light".to_string()
                },
            ),
        ] {
            if runner.which("gsettings").is_some() {
                let _ = runner.run(
                    "gsettings",
                    &["set", "org.gnome.desktop.interface", key, &value],
                );
            }
        }
        if runner.which("gsettings").is_some() {
            let _ = runner.run(
                "gsettings",
                &[
                    "set",
                    "org.gnome.desktop.wm.preferences",
                    "button-layout",
                    ":minimize,maximize,close",
                ],
            );
        }
    }

    let radius_css = std::fs::read_to_string(repo.join("configs/gtk/gtk-radius.css"))
        .unwrap_or_else(|_| RADIUS_CSS.to_string());
    let controls3 = std::fs::read_to_string(repo.join("configs/gtk/gtk3-window-controls.css"))
        .unwrap_or_else(|_| CONTROLS_GTK3_CSS.to_string());
    let controls4 = std::fs::read_to_string(repo.join("configs/gtk/gtk4-window-controls.css"))
        .unwrap_or_else(|_| CONTROLS_GTK4_CSS.to_string());
    for path in gtk::apply(paths, &radius_css, &controls3, &controls4, options.dry_run)? {
        report.changed(path);
    }

    apply_qt(paths, tokens, report, options)?;

    if runner.which("flatpak").is_some() && !options.dry_run {
        for fs in [
            "xdg-config/gtk-3.0:ro",
            "xdg-config/gtk-4.0:ro",
            "xdg-data/icons:ro",
            "xdg-config/kdeglobals:ro",
            "xdg-data/color-schemes:ro",
        ] {
            let _ = runner.run("flatpak", &["override", "--user", "--filesystem", fs]);
        }
    }
    Ok(())
}

fn gtk_theme_name(dark: bool) -> &'static str {
    let preferred = if dark { "adw-gtk3-dark" } else { "adw-gtk3" };
    if std::path::Path::new("/usr/share/themes")
        .join(preferred)
        .is_dir()
    {
        preferred
    } else {
        "Adwaita"
    }
}

fn apply_qt(
    paths: &Paths,
    tokens: &Tokens,
    report: &mut ApplyReport,
    options: &ApplyOptions,
) -> Result<()> {
    let dark = is_dark(paths);
    let scheme = if dark {
        "CosmicDark.conf"
    } else {
        "CosmicLight.conf"
    };
    let icon = if dark { "breeze-dark" } else { "breeze" };
    for dir in [
        paths.config_home.join("qt5ct"),
        paths.config_home.join("qt6ct"),
    ] {
        let file = dir.join(format!(
            "{}.conf",
            dir.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("qt")
        ));
        if !file.is_file() {
            continue;
        }
        let existing = std::fs::read_to_string(&file)?;
        let colors = dir.join("colors").join(scheme);
        let mut updated = set_ini_value(
            &existing,
            "Appearance",
            "color_scheme_path",
            &colors.to_string_lossy(),
        );
        updated = set_ini_value(&updated, "Appearance", "icon_theme", icon);
        updated = set_ini_value(&updated, "Appearance", "custom_palette", "true");
        if options.dry_run {
            report.changed(file.display().to_string());
        } else if write_if_changed(&file, updated)? {
            report.changed(file.display().to_string());
        }
    }
    let _ = tokens;
    Ok(())
}

fn set_ini_value(text: &str, section: &str, key: &str, value: &str) -> String {
    let header = format!("[{section}]");
    let mut lines: Vec<String> = text.lines().map(ToOwned::to_owned).collect();
    let mut section_index = None;
    for (index, line) in lines.iter().enumerate() {
        if line.trim() == header {
            section_index = Some(index);
            break;
        }
    }
    let Some(start) = section_index else {
        if !lines.is_empty() && !lines.last().is_some_and(|line| line.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push(header);
        lines.push(format!("{key}={value}"));
        return lines.join("\n") + "\n";
    };

    let end = lines[start + 1..]
        .iter()
        .position(|line| line.trim_start().starts_with('['))
        .map(|offset| start + 1 + offset)
        .unwrap_or(lines.len());
    for line in &mut lines[start + 1..end] {
        if line.trim_start().starts_with(&format!("{key}=")) {
            *line = format!("{key}={value}");
            return lines.join("\n") + "\n";
        }
    }
    lines.insert(start + 1, format!("{key}={value}"));
    lines.join("\n") + "\n"
}

fn apply_icons(
    paths: &Paths,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    report: &mut ApplyReport,
    options: &ApplyOptions,
) -> Result<()> {
    let destination = paths.icons().join("DreamOS");
    if !options.dry_run {
        std::fs::create_dir_all(&destination)?;
        backup::copy_tree(&repo.join("assets/icons/DreamOS"), &destination)?;
    }
    let map_path = repo.join("configs/icons/cosmic-app-map.tsv");
    let apps = destination.join("scalable/apps");
    if !options.dry_run {
        std::fs::create_dir_all(&apps)?;
    }

    if let Ok(map) = std::fs::read_to_string(&map_path) {
        let mut managed = Vec::new();
        for line in map.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split('\t');
            let Some(app) = parts.next() else { continue };
            let Some(target) = parts.next() else { continue };
            managed.push(app.to_string());
            if let Some(source) = crate::icons::find(target, Some("WhiteSur-grey-dark"), None)
                .or_else(|| crate::icons::find(target, None, None))
            {
                let link = apps.join(format!("{app}.svg"));
                if options.dry_run {
                    report.changed(link.display().to_string());
                } else {
                    remove_path_if_exists(&link)?;
                    std::os::unix::fs::symlink(source, link)?;
                }
            } else {
                report.warn(format!("icon not found: {target} for {app}"));
            }
        }
        if !options.dry_run {
            if let Ok(entries) = std::fs::read_dir(&apps) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let Some(stem) = name.strip_suffix(".svg") else {
                        continue;
                    };
                    if entry.path().is_symlink() && !managed.iter().any(|item| item == stem) {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
        }
    }

    if !options.dry_run && runner.which("gtk-update-icon-cache").is_some() {
        let _ = runner.run(
            "gtk-update-icon-cache",
            &["-f", "-t", &destination.to_string_lossy()],
        );
    }
    if let Some(tk) = paths.cosmic_component("com.system76.CosmicTk") {
        let path = tk.join("icon_theme");
        let contents = format!("\"{}\"\n", tokens.icon_theme);
        if !options.dry_run && write_if_changed(&path, contents)? {
            report.changed(path.display().to_string());
        }
    }
    Ok(())
}

fn apply_cursor(
    paths: &Paths,
    tokens: &Tokens,
    _repo: &Path,
    runner: &dyn Runner,
    report: &mut ApplyReport,
    options: &ApplyOptions,
) -> Result<()> {
    let theme = &tokens.cursor.theme;
    match crate::cursor::sync(paths, theme, options.dry_run) {
        Ok(_) => {}
        Err(err) => report.warn(format!("cursor sync: {err:#}")),
    }
    let env = format!(
        "QT_QPA_PLATFORMTHEME=qt5ct\nXCURSOR_THEME={theme}\nXCURSOR_SIZE={}\nXCURSOR_PATH={}/.icons:{}/icons:/usr/share/icons:/usr/share/pixmaps\nINTEL_DEBUG=noccs\n",
        tokens.cursor.size,
        paths.home.display(),
        paths.data_home.display()
    );
    let env_path = paths.environment_d().join("dream-os.conf");
    if options.dry_run {
        report.changed(env_path.display().to_string());
    } else if write_if_changed(&env_path, env)? {
        report.changed(env_path.display().to_string());
    }

    if !options.dry_run && runner.which("flatpak").is_some() {
        let _ = runner.run(
            "flatpak",
            &[
                "override",
                "--user",
                &format!("--filesystem={}:ro", paths.home.join(".icons").display()),
                &format!("--env=XCURSOR_THEME={theme}"),
                &format!("--env=XCURSOR_SIZE={}", tokens.cursor.size),
                &format!(
                    "--env=XCURSOR_PATH={}/.icons:{}/icons:/usr/share/icons:/usr/share/pixmaps",
                    paths.home.display(),
                    paths.data_home.display()
                ),
                "--env=INTEL_DEBUG=noccs",
            ],
        );
    }
    Ok(())
}

fn apply_app_theme_prefs(
    paths: &Paths,
    report: &mut ApplyReport,
    options: &ApplyOptions,
) -> Result<()> {
    let zap = paths
        .home
        .join(".var/app/com.rtosta.zapzap/config/ZapZap/ZapZap.conf");
    if !zap.is_file() {
        return Ok(());
    }
    let text = std::fs::read_to_string(&zap)?;
    let mut lines: Vec<String> = text.lines().map(ToOwned::to_owned).collect();
    let mut found = false;
    for line in &mut lines {
        if line.starts_with("theme=") {
            *line = "theme=auto".to_string();
            found = true;
        }
    }
    if !found {
        lines.push("theme=auto".to_string());
    }
    let output = lines.join("\n") + "\n";
    if output != text {
        if options.dry_run {
            report.changed(zap.display().to_string());
        } else if write_if_changed(&zap, output)? {
            report.changed(zap.display().to_string());
        }
    }
    Ok(())
}

fn write_key(
    dir: &Path,
    key: &str,
    value: &str,
    report: &mut ApplyReport,
    options: &ApplyOptions,
) -> Result<()> {
    let path = dir.join(key);
    if options.dry_run {
        report.changed(path.display().to_string());
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    if write_if_changed(&path, value)? {
        report.changed(path.display().to_string());
    }
    Ok(())
}

fn remove_key(
    dir: &Path,
    key: &str,
    report: &mut ApplyReport,
    options: &ApplyOptions,
) -> Result<()> {
    let path = dir.join(key);
    if path.exists() {
        if options.dry_run {
            report.changed(format!("remove {}", path.display()));
        } else {
            std::fs::remove_file(&path)?;
            report.changed(format!("remove {}", path.display()));
        }
    }
    Ok(())
}

pub fn is_dark(paths: &Paths) -> bool {
    let path = paths
        .cosmic_component("com.system76.CosmicTheme.Mode")
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTheme.Mode/v1"))
        .join("is_dark");
    let value = std::fs::read_to_string(path).unwrap_or_default();
    !matches!(value.trim(), "false")
}

pub fn revert(paths: &Paths) -> Result<crate::backup::BackupManifest> {
    backup::restore_latest(paths)
}

/// Recompute only the panel/dock layout after optional applets change.
pub fn refresh_panel(paths: &Paths, tokens: &Tokens, dry_run: bool) -> Result<ApplyReport> {
    let mut report = ApplyReport::default();
    apply_panel(
        paths,
        tokens,
        &mut report,
        &ApplyOptions {
            dry_run,
            skip_backup: true,
            restart_panel: false,
        },
    )?;
    Ok(report)
}

pub fn sync(
    paths: &Paths,
    compat: &Compat,
    tokens: &Tokens,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
) -> Result<Vec<PathBuf>> {
    let mut changed = tokens.apply_resolved(paths, compat, dry_run)?;
    let mut report = ApplyReport::default();
    apply_gtk(
        paths,
        tokens,
        repo,
        runner,
        &mut report,
        &ApplyOptions {
            dry_run,
            skip_backup: true,
            restart_panel: false,
        },
    )?;
    changed.extend(report.changed.into_iter().map(PathBuf::from));
    Ok(changed)
}

pub fn load_repo_env() -> PathBuf {
    if let Some(repo) = std::env::var_os("DREAM_OS_REPO") {
        return PathBuf::from(repo);
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::FakeRunner;

    fn setup() -> (tempfile::TempDir, Paths, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let repo = tmp.path().join("repo");
        for path in [
            "configs/gtk/gtk-radius.css",
            "configs/gtk/gtk3-window-controls.css",
            "configs/gtk/gtk4-window-controls.css",
            "configs/icons/cosmic-app-map.tsv",
            "assets/icons/DreamOS/scalable/actions/icon.svg",
        ] {
            let path = repo.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "/* css */\n").unwrap();
        }
        std::fs::write(
            repo.join("assets/icons/DreamOS/index.theme"),
            "[Icon Theme]\nName=DreamOS\n",
        )
        .unwrap();
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicTheme.Dark/v2")).unwrap();
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicTheme.Light/v2")).unwrap();
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicTheme.Mode/v1")).unwrap();
        std::fs::write(
            paths
                .cosmic()
                .join("com.system76.CosmicTheme.Mode/v1/is_dark"),
            "true\n",
        )
        .unwrap();
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicPanel.Panel/v1")).unwrap();
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicPanel.Dock/v1")).unwrap();
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicComp/v1")).unwrap();
        std::fs::create_dir_all(paths.gtk(3)).unwrap();
        std::fs::create_dir_all(paths.gtk(4)).unwrap();
        (tmp, paths, repo)
    }

    #[test]
    fn applies_panel_and_gtk_without_touching_unknown_applets() {
        let (_tmp, paths, repo) = setup();
        std::fs::write(
            paths
                .cosmic()
                .join("com.system76.CosmicPanel.Panel/v1/plugins_wings"),
            "Some(([\"user.applet\"], []))\n",
        )
        .unwrap();
        std::fs::create_dir_all(paths.applications()).unwrap();
        for app in [
            "dev.cappsy.CosmicExtAppletLogoMenu",
            "io.github.marcelogomes90.cosmic-ext-applet-status-hub",
        ] {
            std::fs::write(
                paths.applications().join(format!("{app}.desktop")),
                "[Desktop Entry]\nType=Application\nName=Test\nExec=true\n",
            )
            .unwrap();
        }
        let compat = Compat::detect(&paths, &FakeRunner::new());
        let tokens = Tokens::default();
        let report = apply(
            &paths,
            &compat,
            &tokens,
            &repo,
            &FakeRunner::new(),
            &ApplyOptions::default(),
        )
        .unwrap();
        assert!(!report.changed.is_empty());
        let wings = std::fs::read_to_string(
            paths
                .cosmic()
                .join("com.system76.CosmicPanel.Panel/v1/plugins_wings"),
        )
        .unwrap();
        assert!(wings.contains("user.applet"));
        assert!(wings.contains("dev.cappsy.CosmicExtAppletLogoMenu"));
        assert!(paths.gtk(4).join("gtk.css").exists());
    }

    #[test]
    fn dry_run_writes_nothing() {
        let (_tmp, paths, repo) = setup();
        let compat = Compat::detect(&paths, &FakeRunner::new());
        let report = apply(
            &paths,
            &compat,
            &Tokens::default(),
            &repo,
            &FakeRunner::new(),
            &ApplyOptions {
                dry_run: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!report.changed.is_empty());
        assert!(
            !paths
                .cosmic()
                .join("com.system76.CosmicPanel.Panel/v1/plugins_wings")
                .exists()
        );
    }

    #[test]
    fn set_ini_value_updates_without_losing_other_keys() {
        let input = "[Appearance]\nicon_theme=old\ncustom_palette=false\n\n[Other]\nx=1\n";
        let output = set_ini_value(input, "Appearance", "icon_theme", "breeze-dark");
        assert!(output.contains("icon_theme=breeze-dark"));
        assert!(output.contains("custom_palette=false"));
        assert!(output.contains("[Other]"));
    }

    #[test]
    fn qt_theme_paths_are_updated_when_files_exist() {
        let (_tmp, paths, repo) = setup();
        let qt = paths.config_home.join("qt5ct");
        std::fs::create_dir_all(qt.join("colors")).unwrap();
        std::fs::write(qt.join("qt5ct.conf"), "[Appearance]\nicon_theme=old\n").unwrap();
        let compat = Compat::detect(&paths, &FakeRunner::new());
        apply(
            &paths,
            &compat,
            &Tokens::default(),
            &repo,
            &FakeRunner::new(),
            &ApplyOptions::default(),
        )
        .unwrap();
        let text = std::fs::read_to_string(qt.join("qt5ct.conf")).unwrap();
        assert!(text.contains("icon_theme=breeze-dark"));
        assert!(text.contains("custom_palette=true"));
        assert!(text.contains("CosmicDark.conf"));
    }

    #[test]
    fn revert_restores_the_panel() {
        let (_tmp, paths, repo) = setup();
        let panel = paths.cosmic().join("com.system76.CosmicPanel.Panel/v1");
        std::fs::write(panel.join("plugins_wings"), "Some(([\"old\"], []))\n").unwrap();
        let compat = Compat::detect(&paths, &FakeRunner::new());
        apply(
            &paths,
            &compat,
            &Tokens::default(),
            &repo,
            &FakeRunner::new(),
            &ApplyOptions::default(),
        )
        .unwrap();
        revert(&paths).unwrap();
        assert_eq!(
            std::fs::read_to_string(panel.join("plugins_wings")).unwrap(),
            "Some(([\"old\"], []))\n"
        );
    }
}
