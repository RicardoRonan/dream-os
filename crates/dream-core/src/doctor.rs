use std::path::Path;

use crate::compat::Compat;
use crate::paths::Paths;
use crate::process::Runner;
use crate::theme::Tokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Warn,
    Fail,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub status: Status,
    pub detail: String,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    pub fn add(&mut self, name: impl Into<String>, status: Status, detail: impl Into<String>) {
        self.checks.push(Check {
            name: name.into(),
            status,
            detail: detail.into(),
        });
    }

    pub fn ok(&mut self, name: impl Into<String>, detail: impl Into<String>) {
        self.add(name, Status::Ok, detail);
    }

    pub fn warn(&mut self, name: impl Into<String>, detail: impl Into<String>) {
        self.add(name, Status::Warn, detail);
    }

    pub fn fail(&mut self, name: impl Into<String>, detail: impl Into<String>) {
        self.add(name, Status::Fail, detail);
    }

    pub fn failures(&self) -> usize {
        self.checks
            .iter()
            .filter(|check| check.status == Status::Fail)
            .count()
    }

    pub fn warnings(&self) -> usize {
        self.checks
            .iter()
            .filter(|check| check.status == Status::Warn)
            .count()
    }

    pub fn render(&self) -> String {
        let mut output = String::new();
        for check in &self.checks {
            let label = match check.status {
                Status::Ok => "OK",
                Status::Warn => "WARN",
                Status::Fail => "FAIL",
            };
            output.push_str(&format!(
                "  {label:<4} {:<34} {}\n",
                check.name, check.detail
            ));
        }
        output
    }
}

pub fn run(paths: &Paths, compat: &Compat, runner: &dyn Runner) -> Report {
    let mut report = Report::default();
    let tokens = Tokens::load(paths).unwrap_or_default();

    match compat.version() {
        Some(version) => report.ok("COSMIC detected", version.to_string()),
        None => report.fail("COSMIC detected", "no package version found"),
    }
    if compat.at_least(1, 11) {
        report.ok("COSMIC supported", compat.summary());
    } else {
        report.warn("COSMIC supported", "older than the supported 1.11 floor");
    }

    if runner.which("cosmic-settings").is_some() {
        report.ok("cosmic-settings", "available");
    } else {
        report.fail("cosmic-settings", "not found in PATH");
    }

    for mode in ["Dark", "Light"] {
        let component = format!("com.system76.CosmicTheme.{mode}");
        let dir = paths
            .cosmic_component(&component)
            .unwrap_or_else(|| paths.cosmic().join(&component).join("v2"));
        let path = dir.join("name");
        let ok = std::fs::read_to_string(&path)
            .map(|value| value.contains("dream-os"))
            .unwrap_or(false);
        report.add(
            format!("{mode} theme applied"),
            if ok { Status::Ok } else { Status::Fail },
            path.display().to_string(),
        );
    }

    for major in [3, 4] {
        let path = paths.gtk(major).join("gtk.css");
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        report.add(
            format!("GTK{major} radius block"),
            if text.contains(crate::gtk::RADIUS_BEGIN) {
                Status::Ok
            } else {
                Status::Fail
            },
            path.display().to_string(),
        );
        // Window controls are opt-in; only check the block while they are on.
        if paths.dream_state().join("window-controls.state").is_file() {
            report.add(
                format!("GTK{major} window controls"),
                if text.contains(crate::gtk::CONTROLS_BEGIN) {
                    Status::Ok
                } else {
                    Status::Fail
                },
                path.display().to_string(),
            );
        }
    }

    let theme = paths.icons().join("DreamOS-Monochrome/index.theme");
    report.add(
        "window-control icon theme",
        if theme.is_file() {
            Status::Ok
        } else {
            Status::Fail
        },
        theme.display().to_string(),
    );

    let status_hub = "io.github.marcelogomes90.cosmic-ext-applet-status-hub.desktop";
    let hub_paths = [
        paths.applications().join(status_hub),
        Path::new("/var/lib/flatpak/exports/share/applications").join(status_hub),
    ];
    report.add(
        "Status Hub installed",
        if hub_paths.iter().any(|path| path.is_file()) {
            Status::Ok
        } else {
            Status::Warn
        },
        "optional tray host",
    );

    let services_config = crate::services::ServicesConfig::load(paths);
    for (unit, label) in [
        ("dream-os-appearance.timer", "appearance sync timer"),
        ("dream-os-bt-sbc-xq.service", "SBC-XQ service"),
        ("dream-os-mouse.service", "mouse relay service"),
        ("dream-os-ds4.service", "DS4 tray service"),
    ] {
        if crate::services::service_key(unit).is_some_and(|key| !services_config.enabled(key)) {
            report.ok(label, "disabled by services.toml");
            continue;
        }
        if runner.which("systemctl").is_none() {
            report.warn(label, "systemctl unavailable");
            continue;
        }
        let output = runner.run("systemctl", &["--user", "is-enabled", unit]);
        let enabled = output.map(|output| output.ok()).unwrap_or(false);
        report.add(
            label,
            if enabled { Status::Ok } else { Status::Warn },
            unit.to_string(),
        );
    }

    let patched_panel = paths.bin().join("cosmic-panel");
    if patched_panel.is_file() {
        let installed = compat
            .version()
            .map(ToString::to_string)
            .unwrap_or_default();
        report.warn(
            "patched panel present",
            format!("{installed}; verify it matches COSMIC before login"),
        );
    }

    report.ok(
        "tokens",
        format!(
            "radii {}/{}/{}/{} dock {} handle {}",
            tokens.radius.xs,
            tokens.radius.s,
            tokens.radius.m,
            tokens.radius.l,
            tokens.dock.radius,
            tokens.dock_handle(paths)
        ),
    );

    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::FakeRunner;

    #[test]
    fn missing_theme_is_a_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let compat = Compat::detect(&paths, &FakeRunner::new());
        let report = run(&paths, &compat, &FakeRunner::new());
        assert!(report.failures() >= 2);
    }

    #[test]
    fn report_renders_labels() {
        let mut report = Report::default();
        report.ok("a", "b");
        report.warn("c", "d");
        report.fail("e", "f");
        let text = report.render();
        assert!(text.contains("OK"));
        assert!(text.contains("WARN"));
        assert!(text.contains("FAIL"));
    }
}
