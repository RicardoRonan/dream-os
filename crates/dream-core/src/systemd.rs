use std::path::Path;

use anyhow::Result;

use crate::atomic::write_if_changed;
use crate::paths::Paths;
use crate::process::{Runner, run_checked};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub name: String,
    pub contents: String,
}

impl Unit {
    pub fn path(&self, paths: &Paths) -> std::path::PathBuf {
        paths.units().join(&self.name)
    }
}

pub fn install(
    paths: &Paths,
    units: &[Unit],
    runner: &dyn Runner,
    enable: bool,
    dry_run: bool,
) -> Result<Vec<String>> {
    let mut changed = Vec::new();
    if dry_run {
        return Ok(units
            .iter()
            .map(|unit| unit.path(paths).display().to_string())
            .collect());
    }
    std::fs::create_dir_all(paths.units())?;
    for unit in units {
        let path = unit.path(paths);
        if write_if_changed(&path, &unit.contents)? {
            changed.push(path.display().to_string());
        }
    }
    if enable && !units.is_empty() {
        let _ = run_checked(runner, "systemctl", &["--user", "daemon-reload"]);
        for unit in units {
            if unit.name.ends_with(".service")
                || unit.name.ends_with(".timer")
                || unit.name.ends_with(".path")
            {
                let _ = run_checked(runner, "systemctl", &["--user", "enable", &unit.name]);
                if unit.name.ends_with(".timer") || unit.name.ends_with(".path") {
                    // enable only creates symlinks; start the timer/path now so
                    // it works without a re-login.
                    let _ = run_checked(runner, "systemctl", &["--user", "start", &unit.name]);
                } else if unit.contents.contains("[Install]") {
                    // Long-running user services should pick up the new unit
                    // immediately instead of waiting for the next login.
                    let _ = run_checked(runner, "systemctl", &["--user", "restart", &unit.name]);
                }
            }
        }
    }
    Ok(changed)
}

pub fn remove(paths: &Paths, names: &[&str], runner: &dyn Runner) -> Result<()> {
    for name in names {
        let _ = runner.run("systemctl", &["--user", "disable", "--now", name]);
        let path = paths.units().join(name);
        if path.exists() {
            std::fs::remove_file(path)?;
        }
    }
    let _ = runner.run("systemctl", &["--user", "daemon-reload"]);
    Ok(())
}

pub fn service(name: &str, description: &str, exec: &str, after: &[&str]) -> Unit {
    let mut contents = format!("[Unit]\nDescription={description}\n");
    if !after.is_empty() {
        contents.push_str(&format!("After={}\n", after.join(" ")));
    }
    contents.push_str("\n[Service]\nType=simple\n");
    contents.push_str(&format!("ExecStart={exec}\n"));
    contents.push_str("Restart=on-failure\nRestartSec=3\n\n[Install]\nWantedBy=default.target\n");
    Unit {
        name: format!("{name}.service"),
        contents,
    }
}

pub fn oneshot(name: &str, description: &str, exec: &str, after: &[&str]) -> Unit {
    let mut contents = format!("[Unit]\nDescription={description}\n");
    if !after.is_empty() {
        contents.push_str(&format!("After={}\n", after.join(" ")));
    }
    contents.push_str("\n[Service]\nType=oneshot\n");
    contents.push_str(&format!("ExecStart={exec}\n"));
    Unit {
        name: format!("{name}.service"),
        contents,
    }
}

pub fn timer(name: &str, description: &str, unit: &str, every_minutes: u32) -> Unit {
    Unit {
        name: format!("{name}.timer"),
        contents: format!(
            "[Unit]\nDescription={description}\n\n[Timer]\nOnBootSec=1min\nOnUnitActiveSec={every_minutes}min\nUnit={unit}\n\n[Install]\nWantedBy=timers.target\n"
        ),
    }
}

pub fn path_unit(name: &str, description: &str, watched: &Path, unit: &str) -> Unit {
    Unit {
        name: format!("{name}.path"),
        contents: format!(
            "[Unit]\nDescription={description}\n\n[Path]\nPathChanged={}\nUnit={unit}\n\n[Install]\nWantedBy=paths.target\n",
            watched.display()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::FakeRunner;

    #[test]
    fn installs_without_a_systemd_session() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let unit = service("dream-test", "Test", "%h/.local/bin/dream test", &[]);
        install(&paths, &[unit], &FakeRunner::new(), false, false).unwrap();
        assert!(paths.units().join("dream-test.service").exists());
    }

    #[test]
    fn service_has_restart_policy() {
        let unit = service("x", "X", "true", &["graphical-session.target"]);
        assert!(unit.contents.contains("Restart=on-failure"));
        assert!(unit.contents.contains("After=graphical-session.target"));
    }
}
