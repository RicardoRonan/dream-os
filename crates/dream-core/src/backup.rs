use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::atomic::replace_path;
use crate::paths::Paths;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupEntry {
    pub label: String,
    pub source: PathBuf,
    pub stored: PathBuf,
    pub kind: EntryKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryKind {
    File,
    Dir,
    Symlink,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupManifest {
    pub id: String,
    pub created: String,
    pub entries: Vec<BackupEntry>,
}

#[derive(Clone, Debug)]
pub struct BackupSet {
    pub dir: PathBuf,
    pub manifest: BackupManifest,
}

impl Paths {
    pub fn latest_backup(&self) -> Option<PathBuf> {
        let latest = self.backups().join("latest");
        if latest.exists() {
            std::fs::canonicalize(&latest).ok()
        } else {
            None
        }
    }
}

/// Snapshot a set of paths into a timestamped directory and update `latest`.
///
/// Missing sources are skipped; they are not an error. This mirrors the old
/// Bash behaviour while making the result machine-readable.
pub fn create(paths: &Paths, sources: &[(&str, PathBuf)]) -> Result<BackupSet> {
    let id = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let dir = paths.backups().join(&id);
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("creating backup directory {}", dir.display()))?;

    let mut entries = Vec::new();
    for (label, source) in sources {
        let Ok(meta) = std::fs::symlink_metadata(source) else {
            continue;
        };
        let stored = dir.join(sanitize_label(label));
        let kind = if meta.file_type().is_symlink() {
            let target = std::fs::read_link(source)?;
            std::os::unix::fs::symlink(&target, &stored)?;
            EntryKind::Symlink
        } else if meta.is_dir() {
            copy_tree(source, &stored)?;
            EntryKind::Dir
        } else {
            if let Some(parent) = stored.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(source, &stored)?;
            EntryKind::File
        };
        entries.push(BackupEntry {
            label: (*label).to_string(),
            source: source.clone(),
            stored,
            kind,
        });
    }

    let manifest = BackupManifest {
        id: id.clone(),
        created: Local::now().to_rfc3339(),
        entries,
    };
    let manifest_path = dir.join("manifest.json");
    std::fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).context("serializing backup manifest")?,
    )?;

    let latest = paths.backups().join("latest");
    replace_path(&latest)?;
    std::os::unix::fs::symlink(&dir, latest)?;
    Ok(BackupSet { dir, manifest })
}

/// Restore the newest complete backup over the live paths.
pub fn restore_latest(paths: &Paths) -> Result<BackupManifest> {
    let latest = paths
        .latest_backup()
        .context("no Dream OS backup found under ~/.config/dream-os/backups")?;
    let manifest_path = latest.join("manifest.json");
    let manifest: BackupManifest = serde_json::from_slice(
        &std::fs::read(&manifest_path)
            .with_context(|| format!("reading {}", manifest_path.display()))?,
    )
    .context("parsing backup manifest")?;

    for entry in &manifest.entries {
        restore_entry(&latest, entry)?;
    }
    Ok(manifest)
}

fn restore_entry(root: &Path, entry: &BackupEntry) -> Result<()> {
    let stored = if entry.stored.is_absolute() {
        entry.stored.clone()
    } else {
        root.join(&entry.stored)
    };
    if !stored.exists() && !stored.is_symlink() {
        return Ok(());
    }
    replace_path(&entry.source)?;
    if let Some(parent) = entry.source.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match entry.kind {
        EntryKind::Symlink => {
            let target = std::fs::read_link(&stored)?;
            std::os::unix::fs::symlink(target, &entry.source)?;
        }
        EntryKind::Dir => copy_tree(&stored, &entry.source)?,
        EntryKind::File => {
            std::fs::copy(&stored, &entry.source)?;
        }
    }
    Ok(())
}

fn sanitize_label(label: &str) -> String {
    let label = label.replace(['/', '\\', ':'], "_");
    if label.is_empty() {
        "entry".to_string()
    } else {
        label
    }
}

pub fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    std::fs::create_dir_all(destination)?;
    for entry in walkdir::WalkDir::new(source).follow_links(false) {
        let entry = entry?;
        let relative = entry.path().strip_prefix(source)?;
        if relative.as_os_str().is_empty() {
            continue;
        }
        let target = destination.join(relative);
        let file_type = entry.file_type();
        if file_type.is_symlink() {
            let link = std::fs::read_link(entry.path())?;
            std::os::unix::fs::symlink(link, target)?;
        } else if file_type.is_dir() {
            std::fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_and_restore_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let live = paths.config_home.join("cosmic/com.example/v1/value");
        std::fs::create_dir_all(live.parent().unwrap()).unwrap();
        std::fs::write(&live, "original").unwrap();

        let backup = create(&paths, &[("value", live.clone())]).unwrap();
        assert!(backup.dir.join("manifest.json").exists());

        std::fs::write(&live, "changed").unwrap();
        restore_latest(&paths).unwrap();
        assert_eq!(std::fs::read_to_string(&live).unwrap(), "original");
    }

    #[test]
    fn backup_skips_missing_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let backup = create(&paths, &[("missing", tmp.path().join("nope"))]).unwrap();
        assert!(backup.manifest.entries.is_empty());
    }

    #[test]
    fn symlinks_are_preserved() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let target = tmp.path().join("target");
        std::fs::write(&target, "x").unwrap();
        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        create(&paths, &[("link", link.clone())]).unwrap();
        std::fs::remove_file(&link).unwrap();
        restore_latest(&paths).unwrap();
        assert!(
            std::fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }
}
