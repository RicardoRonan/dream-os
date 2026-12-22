use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Result;

use dream_core::desktop;
use dream_core::paths::Paths;

use crate::toplevels;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mapping {
    pub app_id: String,
    pub name: String,
    pub icon: String,
    pub exec: String,
}

pub fn mapping_path(paths: &Paths) -> PathBuf {
    // Keep the existing on-disk format so the Python tool and the Rust tool can
    // be run side by side during migration.
    paths.config_home.join("cosmic-dock-fix/aliases.tsv")
}

pub fn load_mappings(path: &Path) -> Result<BTreeMap<String, Mapping>> {
    let mut mappings = BTreeMap::new();
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(mappings),
        Err(err) => return Err(err.into()),
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 2 {
            continue;
        }
        let mapping = Mapping {
            app_id: parts[0].to_string(),
            name: parts[1].to_string(),
            icon: parts.get(2).unwrap_or(&"").to_string(),
            exec: parts.get(3).unwrap_or(&"").to_string(),
        };
        mappings.insert(mapping.app_id.clone(), mapping);
    }
    Ok(mappings)
}

pub fn save_mapping(path: &Path, mapping: &Mapping) -> Result<()> {
    let mut mappings = load_mappings(path)?;
    mappings.insert(mapping.app_id.clone(), mapping.clone());
    let mut text = String::from("# app_id\tName\tIcon\tExec (Icon and Exec may be empty)\n");
    for mapping in mappings.values() {
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            mapping.app_id, mapping.name, mapping.icon, mapping.exec
        ));
    }
    dream_core::atomic::write_if_changed(path, text)?;
    Ok(())
}

pub fn write_alias(paths: &Paths, mapping: &Mapping) -> Result<PathBuf> {
    let target = paths
        .applications()
        .join(format!("{}.desktop", mapping.app_id));
    let icon = if mapping.icon.is_empty() {
        guess_icon(&mapping.name, &mapping.app_id)
    } else {
        mapping.icon.clone()
    };
    let contents = desktop::alias_entry(
        &mapping.app_id,
        &desktop::sanitize_value(&mapping.name),
        &icon,
        if mapping.exec.is_empty() {
            "true"
        } else {
            &mapping.exec
        },
        &mapping.app_id,
    );
    dream_core::atomic::write_if_changed(&target, contents)?;
    Ok(target)
}

pub fn apply(paths: &Paths) -> Result<Vec<PathBuf>> {
    let mappings = load_mappings(&mapping_path(paths))?;
    let mut written = Vec::new();
    for mapping in mappings.values() {
        written.push(write_alias(paths, mapping)?);
    }
    written.extend(remove_stale_aliases(paths, &mappings)?);
    Ok(written)
}

fn remove_stale_aliases(
    paths: &Paths,
    mappings: &BTreeMap<String, Mapping>,
) -> Result<Vec<PathBuf>> {
    let mut removed = Vec::new();
    let Ok(entries) = std::fs::read_dir(paths.applications()) else {
        return Ok(removed);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if !text.contains("X-DreamOsDockAlias=true") && !text.contains("X-CosmicDockFix=true") {
            continue;
        }
        let Some(app_id) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let app_id = app_id.trim_end_matches(".desktop");
        if !mappings.contains_key(app_id) {
            std::fs::remove_file(&path)?;
            removed.push(path);
        }
    }
    Ok(removed)
}

pub fn report(paths: &Paths) -> Result<Vec<(String, String, Option<String>)>> {
    let entries = desktop::all_entries();
    let mut rows = Vec::new();
    for toplevel in toplevels::list()? {
        let app_id = if toplevel.app_id.is_empty() {
            "<empty>".to_string()
        } else {
            toplevel.app_id.clone()
        };
        let resolved = if toplevel.app_id.is_empty() {
            None
        } else {
            desktop::find(&entries, &toplevel.app_id)
                .and_then(desktop::DesktopApp::from_entry)
                .map(|app| app.name)
        };
        rows.push((app_id, toplevel.title, resolved));
    }
    let _ = paths;
    Ok(rows)
}

pub fn watch(paths: &Paths, notify: bool, restart_panel: bool) -> Result<()> {
    use std::collections::BTreeSet;
    let mut handled = BTreeSet::new();
    loop {
        match watch_once(paths, &mut handled, notify, restart_panel) {
            Ok(_) => {}
            Err(err) => tracing::warn!("dock watch: {err:#}"),
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}

fn watch_once(
    paths: &Paths,
    handled: &mut std::collections::BTreeSet<String>,
    notify: bool,
    restart_panel: bool,
) -> Result<bool> {
    let entries = desktop::all_entries();
    let mappings = load_mappings(&mapping_path(paths))?;
    let mut wrote = false;
    for toplevel in toplevels::list()? {
        if toplevel.app_id.is_empty() {
            if handled.insert("<empty>".to_string()) {
                tracing::warn!("window without app_id: {}", toplevel.title);
            }
            continue;
        }
        if desktop::find(&entries, &toplevel.app_id).is_some() {
            continue;
        }
        if !handled.insert(toplevel.app_id.clone()) {
            continue;
        }
        let mapping = mappings.get(&toplevel.app_id).cloned().unwrap_or_else(|| {
            let name = pretty_name(&toplevel.title, &toplevel.app_id);
            Mapping {
                app_id: toplevel.app_id.clone(),
                icon: guess_icon(&name, &toplevel.app_id),
                name,
                exec: String::new(),
            }
        });
        if toplevel.app_id.to_lowercase().ends_with(".exe")
            || mappings.contains_key(&toplevel.app_id)
        {
            write_alias(paths, &mapping)?;
            save_mapping(&mapping_path(paths), &mapping)?;
            wrote = true;
            if notify {
                let _ = notify_rust::Notification::new()
                    .summary("Dock icon fixed")
                    .body(&format!("{} -> {}", mapping.app_id, mapping.name))
                    .show();
            }
        } else {
            tracing::info!(
                "unresolved app_id {}; map it with: dream dock map '{}' 'Name'",
                toplevel.app_id,
                toplevel.app_id
            );
        }
    }
    if wrote && restart_panel {
        let _ = std::process::Command::new("pkill")
            .args(["-x", "cosmic-panel"])
            .status();
    }
    Ok(wrote)
}

pub fn pretty_name(title: &str, app_id: &str) -> String {
    let mut name = title.trim().to_string();
    if name.matches(" - ").count() == 1 {
        name = name.split(" - ").next().unwrap_or(&name).trim().to_string();
    }
    for _ in 0..3 {
        let stripped = strip_parenthetical(&name);
        if stripped == name {
            break;
        }
        name = stripped;
    }
    if name.is_empty() {
        app_id.to_string()
    } else {
        name
    }
}

fn strip_parenthetical(value: &str) -> String {
    let mut result = value.trim().to_string();
    while result.ends_with(')') {
        let Some(start) = result.rfind('(') else {
            break;
        };
        result = result[..start].trim_end().to_string();
    }
    result
}

pub fn guess_icon(name: &str, app_id: &str) -> String {
    let mut candidates = Vec::new();
    for base in [name, app_id, app_id.rsplit('.').next().unwrap_or(app_id)] {
        let slug: String = base
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let slug = slug.trim_matches('-').to_string();
        if !slug.is_empty() {
            candidates.push(slug.clone());
            candidates.push(slug.replace('-', ""));
        }
    }
    for candidate in candidates {
        if dream_core::icons::find(&candidate, None, None).is_some() {
            return candidate;
        }
    }
    if app_id.to_lowercase().ends_with(".exe")
        && dream_core::icons::find("wine", None, None).is_some()
    {
        return "wine".to_string();
    }
    "application-x-executable".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_legacy_tsv() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("aliases.tsv");
        std::fs::write(
            &path,
            "# app_id\tName\tIcon\tExec\nMinecraft.Windows.exe\tMinecraft\tminecraft\t\n",
        )
        .unwrap();
        let mappings = load_mappings(&path).unwrap();
        assert_eq!(
            mappings.get("Minecraft.Windows.exe").unwrap().name,
            "Minecraft"
        );
    }

    #[test]
    fn writes_a_managed_alias() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let mapping = Mapping {
            app_id: "Test.exe".to_string(),
            name: "Test".to_string(),
            icon: "wine".to_string(),
            exec: String::new(),
        };
        let path = write_alias(&paths, &mapping).unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains("StartupWMClass=Test.exe"));
        assert!(text.contains("X-DreamOsDockAlias=true"));
    }

    #[test]
    fn pretty_name_strips_window_suffixes() {
        assert_eq!(
            pretty_name(
                "Minecraft (1.21.50) - Singleplayer",
                "Minecraft.Windows.exe"
            ),
            "Minecraft"
        );
    }
}
