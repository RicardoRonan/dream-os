use std::path::{Path, PathBuf};

use anyhow::Result;
use dream_core::desktop;
use dream_core::paths::Paths;

/// Save the current GUI session's desktop IDs.
pub fn save(_paths: &Paths, output: &Path) -> Result<Vec<String>> {
    let entries = desktop::all_entries();
    let mut saved = Vec::new();

    // Prefer the compositor's real toplevel list: it gives the app_id the
    // window actually uses, including Wine/Flatpak remaps.
    if let Ok(toplevels) = crate::toplevels::list() {
        for toplevel in toplevels {
            if toplevel.app_id.is_empty() {
                continue;
            }
            if let Some(entry) = desktop::find(&entries, &toplevel.app_id) {
                saved.push(entry.id().to_string());
            }
        }
    }

    for entry in &entries {
        let Some(app) = desktop::DesktopApp::from_entry(entry) else {
            continue;
        };
        if app.name.starts_with("COSMIC") {
            continue;
        }
        let Some(exec) = app.exec.as_deref() else {
            continue;
        };
        let first = exec.split_whitespace().next().unwrap_or_default();
        if first.is_empty() {
            continue;
        }
        let base = Path::new(first)
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or(first);
        if process_running(base) {
            saved.push(app.id);
        }
    }
    saved.sort();
    saved.dedup();
    std::fs::create_dir_all(output.parent().unwrap())?;
    std::fs::write(output, format!("{}\n", saved.join("\n")))?;
    Ok(saved)
}

pub fn restore(paths: &Paths, input: &Path, delay: std::time::Duration) -> Result<Vec<String>> {
    let text = std::fs::read_to_string(input)?;
    let mut launched = Vec::new();
    std::thread::sleep(delay);
    for id in text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        if process_running(id) {
            continue;
        }
        let entry = paths.applications().join(format!("{id}.desktop"));
        let entry = if entry.is_file() {
            entry
        } else {
            PathBuf::from("/usr/share/applications").join(format!("{id}.desktop"))
        };
        if !entry.is_file() {
            continue;
        }
        let _ = std::process::Command::new("gtk-launch")
            .arg(id)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        launched.push(id.to_string());
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    Ok(launched)
}

fn process_running(name: &str) -> bool {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return false;
    };
    for entry in entries.flatten() {
        let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) else {
            continue;
        };
        if comm.trim() == name || comm.trim().contains(name) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_probe_finds_init() {
        assert!(process_running("systemd") || process_running("init"));
    }

    #[test]
    fn restore_ignores_comments_and_missing_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let list = tmp.path().join("apps");
        std::fs::write(&list, "# comment\nmissing.app\n").unwrap();
        let launched = restore(&paths, &list, std::time::Duration::ZERO).unwrap();
        assert!(launched.is_empty());
    }
}
