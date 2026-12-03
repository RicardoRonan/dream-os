use std::path::PathBuf;

use anyhow::Result;

use crate::paths::Paths;
use crate::process::Runner;
use crate::systemd::{self, Unit};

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
    fn dry_run_does_not_create_units() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        install(&paths, &FakeRunner::new(), true).unwrap();
        assert!(!paths.units().exists());
    }
}
