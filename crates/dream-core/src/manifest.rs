use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::atomic::write_if_changed;
use crate::paths::Paths;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InstallManifest {
    pub version: u32,
    pub files: Vec<PathBuf>,
}

impl InstallManifest {
    pub fn path(paths: &Paths) -> PathBuf {
        paths.dream_state().join("install-manifest.json")
    }

    pub fn load(paths: &Paths) -> Result<Self> {
        let path = Self::path(paths);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err.into()),
        }
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        let path = Self::path(paths);
        std::fs::create_dir_all(path.parent().unwrap())?;
        write_if_changed(&path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    pub fn record(&mut self, paths: &Paths, file: &Path) {
        if file.starts_with(&paths.home) && !self.files.iter().any(|item| item == file) {
            self.files.push(file.to_path_buf());
        }
    }

    /// Remove only files Dream OS recorded as its own. Empty parent
    /// directories are removed up to (but never including) `$HOME`.
    pub fn uninstall(&self, paths: &Paths) -> Vec<PathBuf> {
        let mut removed = Vec::new();
        for file in self.files.iter().rev() {
            if !file.starts_with(&paths.home) {
                continue;
            }
            match std::fs::remove_file(file) {
                Ok(()) => removed.push(file.clone()),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => continue,
            }
            let mut parent = file.parent();
            while let Some(dir) = parent {
                if dir == paths.home || !dir.starts_with(&paths.home) {
                    break;
                }
                if std::fs::remove_dir(dir).is_err() {
                    break;
                }
                parent = dir.parent();
            }
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_removes_recorded_files_inside_home() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let ours = paths.config_home.join("dream-os/owned");
        std::fs::create_dir_all(ours.parent().unwrap()).unwrap();
        std::fs::write(&ours, "x").unwrap();
        let mut manifest = InstallManifest::default();
        manifest.record(&paths, &ours);
        manifest.record(&paths, Path::new("/etc/passwd"));

        let removed = manifest.uninstall(&paths);
        assert_eq!(removed, vec![ours.clone()]);
        assert!(!ours.exists());
        assert!(Path::new("/etc/passwd").exists());
    }
}
