use std::collections::BTreeSet;
use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::paths::Paths;
use crate::process::Runner;
use crate::systemd::{self, Unit};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ServicesConfig {
    pub disabled: BTreeSet<String>,
}

impl ServicesConfig {
    pub fn path(paths: &Paths) -> PathBuf {
        paths.dream_config().join("services.toml")
    }

    pub fn load(paths: &Paths) -> Self {
        std::fs::read_to_string(Self::path(paths))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        crate::atomic::write_if_changed(&Self::path(paths), toml::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn enabled(&self, key: &str) -> bool {
        !self.disabled.contains(key)
    }
}

pub const SERVICE_KEYS: &[&str] = &[
    "mouse",
    "ds4",
    "bt-xq",
    "dock",
    "hdmi",
    "appearance",
    "gtk-radius",
    "session-save",
];

pub fn service_key(unit_name: &str) -> Option<&'static str> {
    let name = unit_name
        .trim_end_matches(".service")
        .trim_end_matches(".timer")
        .trim_end_matches(".path");
    if name == "dream-os-mouse" {
        Some("mouse")
    } else if name == "dream-os-ds4" {
        Some("ds4")
    } else if name == "dream-os-bt-sbc-xq" {
        Some("bt-xq")
    } else if name == "dream-os-dock" {
        Some("dock")
    } else if name == "dream-os-hdmi-resume" {
        Some("hdmi")
    } else if name == "dream-os-appearance" {
        Some("appearance")
    } else if name == "dream-os-gtk-radius" {
        Some("gtk-radius")
    } else if name == "dream-os-session-save" {
        Some("session-save")
    } else {
        None
    }
}

pub fn set_enabled(
    paths: &Paths,
    runner: &dyn Runner,
    key: &str,
    enabled: bool,
    dry_run: bool,
) -> Result<()> {
    if !SERVICE_KEYS.contains(&key) {
        anyhow::bail!("unknown service: {key}");
    }
    let mut config = ServicesConfig::load(paths);
    if enabled {
        config.disabled.remove(key);
    } else {
        config.disabled.insert(key.to_string());
    }
    if dry_run {
        return Ok(());
    }
    config.save(paths)?;
    for unit in units_with_config(paths, &config) {
        if service_key(&unit.name) != Some(key) {
            continue;
        }
        if enabled {
            let _ = runner.run("systemctl", &["--user", "enable", &unit.name]);
            if unit.name.ends_with(".timer") || unit.name.ends_with(".path") {
                let _ = runner.run("systemctl", &["--user", "start", &unit.name]);
            } else {
                let _ = runner.run("systemctl", &["--user", "restart", &unit.name]);
            }
        } else {
            let _ = runner.run("systemctl", &["--user", "disable", "--now", &unit.name]);
        }
    }
    if !enabled {
        // The filtered unit list no longer contains the disabled service, so
        // stop it explicitly even when a future config change removes the entry.
        for name in all_unit_names() {
            if service_key(name) == Some(key) {
                let _ = runner.run("systemctl", &["--user", "disable", "--now", name]);
            }
        }
    }
    Ok(())
}

fn all_unit_names() -> Vec<&'static str> {
    vec![
        "dream-os-mouse.service",
        "dream-os-ds4.service",
        "dream-os-bt-sbc-xq.service",
        "dream-os-dock.service",
        "dream-os-hdmi-resume.service",
        "dream-os-appearance.service",
        "dream-os-appearance.timer",
        "dream-os-appearance.path",
        "dream-os-gtk-radius.service",
        "dream-os-gtk-radius.timer",
        "dream-os-session-save.service",
        "dream-os-session-save.timer",
    ]
}

pub fn binary(paths: &Paths) -> String {
    let installed = paths.bin().join("dream");
    if installed.is_file() {
        return installed.display().to_string();
    }
    std::env::current_exe()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "dream".to_string())
}

pub fn units(paths: &Paths) -> Vec<Unit> {
    units_with_config(paths, &ServicesConfig::load(paths))
}

pub fn units_with_config(paths: &Paths, config: &ServicesConfig) -> Vec<Unit> {
    let exe = binary(paths);
    let mode_file = paths
        .cosmic_component("com.system76.CosmicTheme.Mode")
        .unwrap_or_else(|| paths.cosmic().join("com.system76.CosmicTheme.Mode/v1"))
        .join("is_dark");
    vec![
        systemd::service(
            "dream-os-mouse",
            "Dream OS - mouse back/forward relay",
            &format!("{exe} mouse"),
            &[],
        ),
        systemd::service(
            "dream-os-ds4",
            "Dream OS - DualShock 4 battery tray",
            &format!("{exe} ds4 tray"),
            &["graphical-session.target"],
        ),
        systemd::service(
            "dream-os-bt-sbc-xq",
            "Dream OS - prefer SBC-XQ on Bluetooth audio devices",
            &format!("{exe} bt-xq watch"),
            &["pipewire.service", "wireplumber.service"],
        ),
        systemd::service(
            "dream-os-dock",
            "Dream OS - COSMIC dock alias watcher",
            &format!("{exe} dock watch"),
            &["graphical-session.target"],
        ),
        systemd::service(
            "dream-os-hdmi-resume",
            "Dream OS - restore the external HDMI output after resume",
            &format!("{exe} hdmi watch"),
            &["graphical-session.target"],
        ),
        systemd::oneshot(
            "dream-os-appearance",
            "Dream OS - keep theme fonts and icons in sync",
            &format!("{exe} appearance sync"),
            &[],
        ),
        systemd::timer(
            "dream-os-appearance",
            "Dream OS - periodically resync theme fonts and icons",
            "dream-os-appearance.service",
            2,
        ),
        systemd::path_unit(
            "dream-os-appearance",
            "Dream OS - react to COSMIC theme mode changes",
            &mode_file,
            "dream-os-appearance.service",
        ),
        systemd::oneshot(
            "dream-os-gtk-radius",
            "Dream OS - restore GTK radius and window controls",
            &format!("{exe} gtk-radius apply"),
            &[],
        ),
        systemd::timer(
            "dream-os-gtk-radius",
            "Dream OS - periodically restore GTK overrides",
            "dream-os-gtk-radius.service",
            2,
        ),
    ]
    .into_iter()
    .filter(|unit| {
        service_key(&unit.name)
            .map(|key| config.enabled(key))
            .unwrap_or(true)
    })
    .collect()
}

pub fn install(paths: &Paths, runner: &dyn Runner, dry_run: bool) -> Result<Vec<String>> {
    if !dry_run {
        // Retire the Python/shell services this control plane replaces. They
        // would otherwise race the Rust services for the same devices/tray.
        for legacy in [
            "dream-os-mouse-buttons.service",
            "ds4-battery-tray.service",
            "cosmic-dock-fix.service",
            "hdmi-resume.service",
        ] {
            let _ = runner.run("systemctl", &["--user", "disable", "--now", legacy]);
            let unit = paths.units().join(legacy);
            if unit.exists() {
                let _ = std::fs::remove_file(unit);
            }
        }
    }
    systemd::install(paths, &units(paths), runner, true, dry_run)
}

pub fn remove(paths: &Paths, runner: &dyn Runner) -> Result<()> {
    let names = [
        "dream-os-mouse.service",
        "dream-os-ds4.service",
        "dream-os-bt-sbc-xq.service",
        "dream-os-dock.service",
        "dream-os-hdmi-resume.service",
        "dream-os-appearance.service",
        "dream-os-appearance.timer",
        "dream-os-appearance.path",
        "dream-os-gtk-radius.service",
        "dream-os-gtk-radius.timer",
        "dream-os-mouse-buttons.service",
        "ds4-battery-tray.service",
        "cosmic-dock-fix.service",
        "hdmi-resume.service",
    ];
    systemd::remove(paths, &names, runner)
}

pub fn status(paths: &Paths, runner: &dyn Runner) -> Vec<(String, bool)> {
    units(paths)
        .into_iter()
        .map(|unit| {
            let output = runner.run("systemctl", &["--user", "is-enabled", &unit.name]);
            let enabled = output.map(|output| output.ok()).unwrap_or(false);
            (unit.name, enabled)
        })
        .collect()
}

pub fn unit_path(paths: &Paths, name: &str) -> PathBuf {
    paths.units().join(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::FakeRunner;

    #[test]
    fn units_are_version_independent_and_use_dream() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let units = units(&paths);
        assert!(
            units
                .iter()
                .any(|unit| unit.name == "dream-os-mouse.service")
        );
        assert!(
            units
                .iter()
                .any(|unit| unit.name == "dream-os-appearance.path")
        );
        assert!(units.iter().all(|unit| unit.contents.contains("dream")));
    }

    #[test]
    fn disabled_services_are_filtered_and_persisted() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        set_enabled(&paths, &FakeRunner::new(), "ds4", false, false).unwrap();
        let config = ServicesConfig::load(&paths);
        assert!(!config.enabled("ds4"));
        assert!(config.enabled("mouse"));
        assert!(
            !units(&paths)
                .iter()
                .any(|unit| unit.name == "dream-os-ds4.service")
        );
        set_enabled(&paths, &FakeRunner::new(), "ds4", true, false).unwrap();
        assert!(
            units(&paths)
                .iter()
                .any(|unit| unit.name == "dream-os-ds4.service")
        );
    }

    #[test]
    fn dry_run_does_not_create_units() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        install(&paths, &FakeRunner::new(), true).unwrap();
        assert!(!paths.units().exists());
    }
}
