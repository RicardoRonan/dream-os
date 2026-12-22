use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::atomic::{remove_path_if_exists, write_if_changed};
use crate::compat::Compat;
use crate::paths::Paths;
use crate::process::Runner;

const CONTROLS_GTK3_CSS: &str = include_str!("../../../configs/gtk/gtk3-window-controls.css");
const CONTROLS_GTK4_CSS: &str = include_str!("../../../configs/gtk/gtk4-window-controls.css");

pub const THEME: &str = "DreamOS-Monochrome";
pub const BASE: &str = "Cosmic-Monochrome-Dark";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub previous_icon_theme: String,
    pub previous_show_minimize: Option<String>,
    pub previous_show_maximize: Option<String>,
    pub previous_decoration: Option<String>,
    pub created_theme: bool,
    pub firefox: Vec<FirefoxRecord>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FirefoxRecord {
    pub chrome: PathBuf,
    pub user_js: PathBuf,
    pub chrome_backup: Option<PathBuf>,
    pub user_js_backup: Option<PathBuf>,
}

#[derive(Clone, Debug, Default)]
pub struct ApplyReport {
    pub changed: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn apply(
    paths: &Paths,
    compat: &Compat,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
) -> Result<ApplyReport> {
    let mut report = ApplyReport::default();
    let source = repo.join("assets/icons/window-controls");
    if !source.join("scalable/actions").is_dir() {
        anyhow::bail!("missing {}", source.display());
    }

    let destination = paths.icons().join(THEME);
    let created = !destination.exists();
    let state_path = paths.dream_state().join("window-controls.state");
    let previous = match std::fs::read(&state_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<State>(&bytes).ok())
    {
        Some(existing) => existing,
        None => State {
            previous_icon_theme: read_theme(paths).unwrap_or_else(|| "DreamOS".to_string()),
            previous_show_minimize: read_text(
                paths
                    .cosmic()
                    .join("com.system76.CosmicTk/v1/show_minimize"),
            ),
            previous_show_maximize: read_text(
                paths
                    .cosmic()
                    .join("com.system76.CosmicTk/v1/show_maximize"),
            ),
            previous_decoration: read_text(
                paths
                    .cosmic()
                    .join("com.system76.CosmicComp/v1/decoration_preference"),
            ),
            created_theme: created,
            firefox: Vec::new(),
        },
    };

    if !dry_run {
        // Window controls keep their own state and Firefox backups. Do not
        // create a general appearance backup here: it would replace the
        // `latest` pointer used by `dream appearance revert`.
        // Inherit the icon theme that was active before (normally DreamOS,
        // which carries the WhiteSur app mappings), so only the window
        // controls change.
        let parent = if previous.previous_icon_theme != THEME {
            format!("{},", previous.previous_icon_theme)
        } else {
            String::new()
        };
        let inherits = format!("{parent}{BASE},hicolor");
        install_theme(
            &source,
            &destination,
            &inherits,
            THEME,
            &mut report,
            dry_run,
        )?;
        set_theme(paths, compat, runner, dry_run, &mut report)?;
        let firefox = apply_firefox(paths, &destination, dry_run, &mut report)?;
        let state = State {
            firefox,
            ..previous
        };
        std::fs::create_dir_all(paths.dream_state())?;
        std::fs::write(state_path, serde_json::to_vec_pretty(&state)?)?;
        let css_files = [3u8, 4u8].map(|major| {
            (
                paths.gtk(major).join("gtk.css"),
                std::fs::read_to_string(
                    repo.join(format!("configs/gtk/gtk{major}-window-controls.css")),
                )
                .unwrap_or_else(|_| {
                    if major == 3 {
                        CONTROLS_GTK3_CSS.to_string()
                    } else {
                        CONTROLS_GTK4_CSS.to_string()
                    }
                }),
            )
        });
        for (path, css) in css_files {
            let existing = std::fs::read_to_string(&path).unwrap_or_default();
            let existing = crate::gtk::strip_block(
                &existing,
                crate::gtk::LEGACY_CONTROLS_BEGIN,
                crate::gtk::CONTROLS_END,
            );
            let updated = crate::gtk::replace_block(
                &existing,
                crate::gtk::CONTROLS_BEGIN,
                crate::gtk::CONTROLS_END,
                &crate::gtk::controls_for_mode(paths, &css),
            );
            if updated != existing {
                crate::atomic::write_atomic(&path, updated)?;
                report.changed.push(path.display().to_string());
            }
        }
    } else {
        report.changed.push(destination.display().to_string());
    }

    Ok(report)
}

fn install_theme(
    source: &Path,
    destination: &Path,
    base: &str,
    theme: &str,
    report: &mut ApplyReport,
    dry_run: bool,
) -> Result<()> {
    let index = format!(
        "[Icon Theme]\nName={theme}\nComment=Monochrome icons with uniform thin window controls\nInherits={base}\nDirectories=scalable/actions,actions/symbolic\n\n[scalable/actions]\nSize=16\nContext=Actions\nType=Scalable\n\n[actions/symbolic]\nSize=16\nContext=Actions\nType=Scalable\n"
    );
    if dry_run {
        report.changed.push(destination.display().to_string());
        return Ok(());
    }
    std::fs::create_dir_all(destination.join("scalable/actions"))?;
    std::fs::create_dir_all(destination.join("actions/symbolic"))?;
    write_if_changed(&destination.join("index.theme"), index)?;

    let icons = [
        "window-minimize-symbolic.svg",
        "window-maximize-symbolic.svg",
        "window-restore-symbolic.svg",
        "view-restore-symbolic.svg",
        "window-close-symbolic.svg",
    ];
    for icon in icons {
        let src = source.join("scalable/actions").join(icon);
        let text =
            std::fs::read_to_string(&src).with_context(|| format!("reading {}", src.display()))?;
        write_if_changed(&destination.join("scalable/actions").join(icon), &text)?;
        write_if_changed(&destination.join("actions/symbolic").join(icon), &text)?;
        let light = text.replace("#CCCCCC", "#5A5A5A");
        let light_name = icon.replace("-symbolic.svg", "-symbolic-light.svg");
        write_if_changed(
            &destination.join("scalable/actions").join(light_name),
            light,
        )?;
    }
    let hover = std::fs::read_to_string(source.join("window-close-hover.svg"))?;
    write_if_changed(
        &destination.join("scalable/actions/window-close-hover.svg"),
        &hover,
    )?;
    write_if_changed(
        &destination.join("scalable/actions/window-close-hover-light.svg"),
        hover.replace("#FF6B6B", "#D93025"),
    )?;
    Ok(())
}

fn set_theme(
    paths: &Paths,
    compat: &Compat,
    runner: &dyn Runner,
    dry_run: bool,
    report: &mut ApplyReport,
) -> Result<()> {
    let tk = paths
        .cosmic_component("com.system76.CosmicTk")
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTk/v1"));
    let dark = paths
        .cosmic_component("com.system76.CosmicTheme.Dark")
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTheme.Dark/v2"));
    let light = paths
        .cosmic_component("com.system76.CosmicTheme.Light")
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTheme.Light/v2"));
    let targets = [
        tk.join("icon_theme"),
        dark.join("icon_theme"),
        light.join("icon_theme"),
    ];
    for path in targets {
        if dry_run {
            report.changed.push(path.display().to_string());
        } else if write_if_changed(&path, format!("\"{THEME}\"\n"))? {
            report.changed.push(path.display().to_string());
        }
    }
    let _ = compat;
    for (path, value) in [
        (
            paths
                .cosmic()
                .join("com.system76.CosmicTk/v1/show_minimize"),
            "true\n",
        ),
        (
            paths
                .cosmic()
                .join("com.system76.CosmicTk/v1/show_maximize"),
            "true\n",
        ),
        (
            paths
                .cosmic()
                .join("com.system76.CosmicComp/v1/decoration_preference"),
            "ClientSide\n",
        ),
    ] {
        if !dry_run && write_if_changed(&path, value)? {
            report.changed.push(path.display().to_string());
        }
    }
    // The appearance sync reads this override; without it the sync puts the
    // plain DreamOS theme back and the custom window buttons disappear.
    if !dry_run {
        std::fs::create_dir_all(paths.dream_state())?;
        write_if_changed(
            &paths.dream_state().join("icon-theme"),
            format!("{THEME}\n"),
        )?;
    }
    if !dry_run && runner.which("gsettings").is_some() {
        let _ = runner.run(
            "gsettings",
            &["set", "org.gnome.desktop.interface", "icon-theme", THEME],
        );
    }
    Ok(())
}

pub fn render_userchrome(destination: &Path) -> String {
    let actions = destination.join("scalable/actions");
    let dark = [
        actions.join("window-minimize-symbolic.svg"),
        actions.join("window-maximize-symbolic.svg"),
        actions.join("window-restore-symbolic.svg"),
        actions.join("window-close-symbolic.svg"),
        actions.join("window-close-hover.svg"),
    ];
    let light = [
        actions.join("window-minimize-symbolic-light.svg"),
        actions.join("window-maximize-symbolic-light.svg"),
        actions.join("window-restore-symbolic-light.svg"),
        actions.join("window-close-symbolic-light.svg"),
        actions.join("window-close-hover-light.svg"),
    ];
    format!(
        "/* Dream OS: thin window controls and red close on hover. */\n\
         @namespace url(http://www.mozilla.org/keymaster/gatekeeper/there.is.only.xul);\n\n\
         .titlebar-button > .toolbarbutton-icon {{ background-size: 16px 16px !important; background-position: center center !important; background-repeat: no-repeat !important; }}\n\
         .titlebar-min > .toolbarbutton-icon {{ background-image: url(\"file://{}\" ) !important; }}\n\
         .titlebar-max > .toolbarbutton-icon {{ background-image: url(\"file://{}\" ) !important; }}\n\
         .titlebar-restore > .toolbarbutton-icon {{ background-image: url(\"file://{}\" ) !important; }}\n\
         .titlebar-close > .toolbarbutton-icon {{ background-image: url(\"file://{}\" ) !important; }}\n\
         .titlebar-close:hover > .toolbarbutton-icon {{ background-image: url(\"file://{}\" ) !important; }}\n\
         @media (prefers-color-scheme: light) {{\n\
           .titlebar-min > .toolbarbutton-icon {{ background-image: url(\"file://{}\" ) !important; }}\n\
           .titlebar-max > .toolbarbutton-icon {{ background-image: url(\"file://{}\" ) !important; }}\n\
           .titlebar-restore > .toolbarbutton-icon {{ background-image: url(\"file://{}\" ) !important; }}\n\
           .titlebar-close > .toolbarbutton-icon {{ background-image: url(\"file://{}\" ) !important; }}\n\
           .titlebar-close:hover > .toolbarbutton-icon {{ background-image: url(\"file://{}\" ) !important; }}\n\
         }}\n",
        dark[0].display(),
        dark[1].display(),
        dark[2].display(),
        dark[3].display(),
        dark[4].display(),
        light[0].display(),
        light[1].display(),
        light[2].display(),
        light[3].display(),
        light[4].display(),
    )
}

fn apply_firefox(
    paths: &Paths,
    destination: &Path,
    dry_run: bool,
    report: &mut ApplyReport,
) -> Result<Vec<FirefoxRecord>> {
    let mut records = Vec::new();
    let profiles = firefox_profiles(paths);
    for profile in profiles {
        if !profile.is_dir() {
            continue;
        }
        let chrome = profile.join("chrome/userChrome.css");
        let user_js = profile.join("user.js");
        if dry_run {
            report.changed.push(chrome.display().to_string());
            continue;
        }
        std::fs::create_dir_all(profile.join("chrome"))?;
        let chrome_backup = backup_existing(&chrome)?;
        let user_js_backup = backup_existing(&user_js)?;
        write_if_changed(&chrome, render_userchrome(destination))?;
        let mut js = std::fs::read_to_string(&user_js).unwrap_or_default();
        if !js.contains("toolkit.legacyUserProfileCustomizations.stylesheets") {
            js.push_str(
                "\nuser_pref(\"toolkit.legacyUserProfileCustomizations.stylesheets\", true);\n",
            );
            write_if_changed(&user_js, js)?;
        }
        records.push(FirefoxRecord {
            chrome,
            user_js,
            chrome_backup,
            user_js_backup,
        });
    }
    Ok(records)
}

fn backup_existing(path: &Path) -> Result<Option<PathBuf>> {
    if !path.is_file() {
        return Ok(None);
    }
    let backup = path.with_extension(format!(
        "{}.dream-os.bak",
        path.extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
    ));
    std::fs::copy(path, &backup)?;
    Ok(Some(backup))
}

fn firefox_profiles(paths: &Paths) -> Vec<PathBuf> {
    let mut profiles = Vec::new();
    let ini = paths.home.join(".config/mozilla/firefox/profiles.ini");
    if let Ok(text) = std::fs::read_to_string(&ini) {
        let mut relative = true;
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("IsRelative=") {
                relative = value.trim() == "1";
            } else if let Some(value) = line.strip_prefix("Path=") {
                let path = if relative {
                    ini.parent().unwrap_or(Path::new(".")).join(value.trim())
                } else {
                    PathBuf::from(value.trim())
                };
                profiles.push(path);
            }
        }
    }
    for root in [
        paths.home.join(".config/mozilla/firefox"),
        paths.home.join(".mozilla/firefox"),
    ] {
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if entry.path().is_dir() && name.contains(".default") {
                    profiles.push(entry.path());
                }
            }
        }
    }
    profiles.sort();
    profiles.dedup();
    profiles
}

pub fn revert(paths: &Paths) -> Result<()> {
    let state_path = paths.dream_state().join("window-controls.state");
    let state: State = serde_json::from_slice(&std::fs::read(&state_path)?)?;
    let tk = paths
        .cosmic_component("com.system76.CosmicTk")
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTk/v1"));
    let dark = paths
        .cosmic_component("com.system76.CosmicTheme.Dark")
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTheme.Dark/v2"));
    let light = paths
        .cosmic_component("com.system76.CosmicTheme.Light")
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTheme.Light/v2"));
    for path in [
        tk.join("icon_theme"),
        dark.join("icon_theme"),
        light.join("icon_theme"),
    ] {
        write_if_changed(&path, format!("\"{}\"\n", state.previous_icon_theme))?;
    }
    restore_key(
        &paths
            .cosmic()
            .join("com.system76.CosmicTk/v1/show_minimize"),
        state.previous_show_minimize.as_deref(),
    )?;
    restore_key(
        &paths
            .cosmic()
            .join("com.system76.CosmicTk/v1/show_maximize"),
        state.previous_show_maximize.as_deref(),
    )?;
    restore_key(
        &paths
            .cosmic()
            .join("com.system76.CosmicComp/v1/decoration_preference"),
        state.previous_decoration.as_deref(),
    )?;
    for major in [3, 4] {
        let path = paths.gtk(major).join("gtk.css");
        if let Ok(existing) = std::fs::read_to_string(&path) {
            let stripped = crate::gtk::strip_block(
                &existing,
                crate::gtk::LEGACY_CONTROLS_BEGIN,
                crate::gtk::CONTROLS_END,
            );
            let stripped = crate::gtk::strip_block(
                &stripped,
                crate::gtk::CONTROLS_BEGIN,
                crate::gtk::CONTROLS_END,
            );
            if stripped != existing {
                crate::atomic::write_atomic(&path, stripped)?;
            }
        }
    }
    if state.created_theme {
        let _ = std::fs::remove_dir_all(paths.icons().join(THEME));
    }
    for record in state.firefox {
        restore_backup(&record.chrome, record.chrome_backup.as_deref())?;
        restore_backup(&record.user_js, record.user_js_backup.as_deref())?;
    }
    write_if_changed(
        &paths.dream_state().join("icon-theme"),
        format!("{}\n", state.previous_icon_theme),
    )?;
    // The GTK sync writes the controls block only while this state exists.
    remove_path_if_exists(&state_path)?;
    Ok(())
}

fn restore_key(path: &Path, value: Option<&str>) -> Result<()> {
    match value {
        Some(value) if !value.is_empty() => {
            write_if_changed(path, format!("{value}\n"))?;
        }
        _ => {
            remove_path_if_exists(path)?;
        }
    }
    Ok(())
}

fn restore_backup(path: &Path, backup: Option<&Path>) -> Result<()> {
    match backup {
        Some(backup) if backup.is_file() => {
            std::fs::copy(backup, path)?;
            std::fs::remove_file(backup)?;
        }
        _ => {
            remove_path_if_exists(path)?;
        }
    }
    Ok(())
}

fn read_text(path: PathBuf) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|value| value.trim().to_string())
}

fn read_theme(paths: &Paths) -> Option<String> {
    read_text(paths.cosmic().join("com.system76.CosmicTk/v1/icon_theme"))
        .map(|value| value.trim_matches('"').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::FakeRunner;

    fn setup() -> (tempfile::TempDir, Paths, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let repo = tmp.path().join("repo");
        for icon in [
            "window-minimize-symbolic.svg",
            "window-maximize-symbolic.svg",
            "window-restore-symbolic.svg",
            "view-restore-symbolic.svg",
            "window-close-symbolic.svg",
            "window-close-hover.svg",
        ] {
            let path = repo
                .join("assets/icons/window-controls/scalable/actions")
                .join(icon);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(
                path,
                "<svg fill=\"#CCCCCC\"><path stroke=\"#FF6B6B\"/></svg>",
            )
            .unwrap();
        }
        std::fs::write(
            repo.join("assets/icons/window-controls/window-close-hover.svg"),
            "<svg fill=\"#FF6B6B\"/>",
        )
        .unwrap();
        for major in [3, 4] {
            let path = repo.join(format!("configs/gtk/gtk{major}-window-controls.css"));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "/* controls */\n").unwrap();
            std::fs::create_dir_all(paths.gtk(major)).unwrap();
            std::fs::write(paths.gtk(major).join("gtk.css"), "base\n").unwrap();
        }
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicTk/v1")).unwrap();
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicComp/v1")).unwrap();
        std::fs::write(
            paths.cosmic().join("com.system76.CosmicTk/v1/icon_theme"),
            "\"Original\"\n",
        )
        .unwrap();
        (tmp, paths, repo)
    }

    #[test]
    fn installs_and_reverts_the_theme() {
        let (_tmp, paths, repo) = setup();
        let compat = Compat::detect(&paths, &FakeRunner::new());
        apply(&paths, &compat, &repo, &FakeRunner::new(), false).unwrap();
        assert!(paths.icons().join(THEME).join("index.theme").is_file());
        assert!(
            paths
                .icons()
                .join(THEME)
                .join("scalable/actions/window-close-hover-light.svg")
                .is_file()
        );
        assert!(
            std::fs::read_to_string(paths.gtk(3).join("gtk.css"))
                .unwrap()
                .contains(crate::gtk::CONTROLS_BEGIN)
        );
        revert(&paths).unwrap();
        assert!(!paths.icons().join(THEME).exists());
        assert!(
            !std::fs::read_to_string(paths.gtk(3).join("gtk.css"))
                .unwrap()
                .contains(crate::gtk::CONTROLS_BEGIN)
        );
    }

    #[test]
    fn a_second_apply_keeps_the_original_state() {
        let (_tmp, paths, repo) = setup();
        let compat = Compat::detect(&paths, &FakeRunner::new());
        apply(&paths, &compat, &repo, &FakeRunner::new(), false).unwrap();
        apply(&paths, &compat, &repo, &FakeRunner::new(), false).unwrap();
        revert(&paths).unwrap();
        assert_eq!(
            std::fs::read_to_string(paths.cosmic().join("com.system76.CosmicTk/v1/icon_theme"))
                .unwrap(),
            "\"Original\"\n"
        );
    }

    #[test]
    fn userchrome_points_at_installed_icons() {
        let (_tmp, paths, _repo) = setup();
        let text = render_userchrome(&paths.icons().join(THEME));
        assert!(text.contains("window-close-hover.svg"));
        assert!(text.contains(THEME));
    }
}
