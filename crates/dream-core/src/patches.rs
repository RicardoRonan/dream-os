use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::compat::Compat;
use crate::paths::Paths;
use crate::process::{Runner, run_checked};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PatchRegistry {
    #[serde(default)]
    pub patch: Vec<Patch>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Patch {
    pub name: String,
    pub component: String,
    pub package: String,
    pub repository: String,
    pub patch: PathBuf,
    pub binary: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub tested: Option<String>,
    #[serde(default)]
    pub unidiff_zero: bool,
    #[serde(default)]
    pub system: bool,
}

impl PatchRegistry {
    pub fn load(path: &Path) -> Result<Self> {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Ok(toml::from_str(&text)?)
    }

    pub fn get(&self, name: &str) -> Option<&Patch> {
        self.patch.iter().find(|patch| patch.name == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatchState {
    Missing,
    Present {
        commit: Option<String>,
        matches: bool,
    },
    System,
}

pub fn status(
    paths: &Paths,
    compat: &Compat,
    registry: &PatchRegistry,
) -> Vec<(String, PatchState)> {
    registry
        .patch
        .iter()
        .map(|patch| {
            if patch.system {
                return (patch.name.clone(), PatchState::System);
            }
            let binary = paths.bin().join(&patch.binary);
            if !binary.is_file() {
                return (patch.name.clone(), PatchState::Missing);
            }
            let marker = marker_path(paths, patch);
            let commit = std::fs::read_to_string(marker)
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty());
            let matches = match (&commit, compat.commit(&patch.package)) {
                (Some(commit), Some(installed)) => installed.starts_with(commit),
                _ => false,
            };
            (patch.name.clone(), PatchState::Present { commit, matches })
        })
        .collect()
}

pub fn apply(
    paths: &Paths,
    compat: &Compat,
    registry: &PatchRegistry,
    repo: &Path,
    name: &str,
    runner: &dyn Runner,
    dry_run: bool,
) -> Result<PathBuf> {
    let patch = registry
        .get(name)
        .with_context(|| format!("unknown patch: {name}"))?;
    if patch.system {
        anyhow::bail!("{name} is a system component; build and install it explicitly");
    }

    let installed_commit = compat.commit(&patch.package).map(ToOwned::to_owned);
    if installed_commit.is_none() {
        anyhow::bail!(
            "could not determine the installed commit for {}; refusing to guess",
            patch.package
        );
    }
    let commit = installed_commit.unwrap();
    let src = paths.cache_home.join("dream-os").join(&patch.component);

    if dry_run {
        return Ok(paths.bin().join(&patch.binary));
    }

    if !src.join(".git").is_dir() {
        std::fs::create_dir_all(src.parent().unwrap())?;
        run_checked(
            runner,
            "git",
            &[
                "clone",
                "--filter=blob:none",
                &patch.repository,
                src.to_string_lossy().as_ref(),
            ],
        )?;
    }
    run_checked(
        runner,
        "git",
        &[
            "-C",
            src.to_string_lossy().as_ref(),
            "fetch",
            "--depth",
            "1",
            "origin",
            &commit,
        ],
    )?;
    run_checked(
        runner,
        "git",
        &[
            "-C",
            src.to_string_lossy().as_ref(),
            "checkout",
            "-q",
            "-f",
            "FETCH_HEAD",
        ],
    )?;
    let patch_path = repo.join(&patch.patch);
    let mut apply_args = vec![
        "-C".to_string(),
        src.to_string_lossy().to_string(),
        "apply".to_string(),
    ];
    if patch.unidiff_zero {
        apply_args.push("--unidiff-zero".to_string());
    }
    apply_args.push("--check".to_string());
    apply_args.push(patch_path.to_string_lossy().to_string());
    let apply_refs: Vec<&str> = apply_args.iter().map(String::as_str).collect();
    run_checked(runner, "git", &apply_refs).with_context(|| {
        format!(
            "{} does not apply to {commit}; rebase {} before installing",
            patch.patch.display(),
            patch.patch.display()
        )
    })?;
    let mut apply_args = vec![
        "-C".to_string(),
        src.to_string_lossy().to_string(),
        "apply".to_string(),
    ];
    if patch.unidiff_zero {
        apply_args.push("--unidiff-zero".to_string());
    }
    apply_args.push(patch_path.to_string_lossy().to_string());
    let apply_refs: Vec<&str> = apply_args.iter().map(String::as_str).collect();
    run_checked(runner, "git", &apply_refs)?;

    let manifest = src.join("Cargo.toml");
    let mut command = vec![
        "build".to_string(),
        "--release".to_string(),
        "--manifest-path".to_string(),
        manifest.to_string_lossy().to_string(),
    ];
    command.extend(patch.args.iter().cloned());
    let refs: Vec<&str> = command.iter().map(String::as_str).collect();
    run_checked(runner, "cargo", &refs)?;

    let built = src.join("target/release").join(&patch.binary);
    if !built.is_file() {
        anyhow::bail!("build produced no binary at {}", built.display());
    }
    std::fs::create_dir_all(paths.bin())?;
    let destination = paths.bin().join(&patch.binary);
    let staged = destination.with_extension("new");
    std::fs::copy(&built, &staged)?;
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(&staged)?.permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&staged, permissions)?;
    std::fs::rename(&staged, &destination)?;
    std::fs::create_dir_all(paths.dream_state())?;
    std::fs::write(marker_path(paths, patch), format!("{commit}\n"))?;
    Ok(destination)
}

pub fn revert(paths: &Paths, registry: &PatchRegistry, name: &str) -> Result<()> {
    let patch = registry
        .get(name)
        .with_context(|| format!("unknown patch: {name}"))?;
    if patch.system {
        anyhow::bail!("{name} is a system component; revert it manually");
    }
    let binary = paths.bin().join(&patch.binary);
    crate::atomic::remove_path_if_exists(&binary)?;
    crate::atomic::remove_path_if_exists(&marker_path(paths, patch))?;
    Ok(())
}

pub fn marker_path(paths: &Paths, patch: &Patch) -> PathBuf {
    paths
        .dream_state()
        .join(format!("patch-{}.commit", patch.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compat::{Compat, PackageVersion};
    use crate::process::FakeRunner;
    use std::collections::BTreeMap;

    fn registry() -> PatchRegistry {
        PatchRegistry {
            patch: vec![Patch {
                name: "panel".into(),
                component: "cosmic-panel".into(),
                package: "cosmic-panel".into(),
                repository: "https://example.invalid/panel".into(),
                patch: PathBuf::from("patches/panel.patch"),
                binary: "cosmic-panel".into(),
                args: vec!["-p".into(), "cosmic-panel-bin".into()],
                tested: Some("1.12.0".into()),
                unidiff_zero: false,
                system: false,
            }],
        }
    }

    fn compat(commit: &str) -> Compat {
        let mut packages = BTreeMap::new();
        packages.insert(
            "cosmic-panel".to_string(),
            PackageVersion {
                version: semver::Version::new(1, 12, 0),
                raw: format!("1.12.0~1~26.04~{commit}"),
                commit: Some(commit.to_string()),
            },
        );
        Compat {
            cosmic: packages.get("cosmic-panel").cloned(),
            packages,
            config_versions: BTreeMap::new(),
            theme_bundles: false,
            background_layout: crate::compat::BackgroundLayout::PerMode,
            notes: Vec::new(),
        }
    }

    #[test]
    fn status_reports_missing_binaries() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let status = status(&paths, &compat("abc1234"), &registry());
        assert_eq!(status[0].1, PatchState::Missing);
    }

    #[test]
    fn status_matches_the_installed_commit() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        std::fs::create_dir_all(paths.bin()).unwrap();
        std::fs::write(paths.bin().join("cosmic-panel"), "binary").unwrap();
        std::fs::create_dir_all(paths.dream_state()).unwrap();
        std::fs::write(paths.dream_state().join("patch-panel.commit"), "abc1234\n").unwrap();
        let status = status(&paths, &compat("abc12345"), &registry());
        assert_eq!(
            status[0].1,
            PatchState::Present {
                commit: Some("abc1234".to_string()),
                matches: true
            }
        );
    }

    #[test]
    fn dry_run_does_not_touch_the_binary() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let result = apply(
            &paths,
            &compat("abc1234"),
            &registry(),
            tmp.path(),
            "panel",
            &FakeRunner::new(),
            true,
        )
        .unwrap();
        assert_eq!(result, paths.bin().join("cosmic-panel"));
        assert!(!result.exists());
    }
}
