use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::compat::Compat;
use crate::paths::Paths;
use crate::process::{Runner, run_checked, run_checked_in};

pub const PATCH: &str = "patches/cosmic-greeter-cutefish.patch";
pub const BACKUP: &str = "cosmic-greeter.dream-os.bak";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub source: Option<String>,
    pub version: Option<String>,
    pub installed: Option<String>,
    pub backup: bool,
    pub marker: Option<String>,
}

pub fn installed_source_commit(compat: &Compat) -> Result<String> {
    compat
        .commit("cosmic-greeter")
        .map(ToOwned::to_owned)
        .context("could not determine the installed cosmic-greeter commit")
}

pub fn cache_source(paths: &Paths) -> PathBuf {
    paths.cache_home.join("dream-os/cosmic-greeter")
}

pub fn build(
    paths: &Paths,
    compat: &Compat,
    repo: &Path,
    runner: &dyn Runner,
    dry_run: bool,
) -> Result<PathBuf> {
    let commit = installed_source_commit(compat)?;
    let src = cache_source(paths);
    let patch = repo.join(PATCH);
    if !patch.is_file() {
        anyhow::bail!("missing {}", patch.display());
    }
    if dry_run {
        return Ok(src.join("target/release/cosmic-greeter"));
    }

    if !src.join(".git").is_dir() {
        std::fs::create_dir_all(src.parent().unwrap())?;
        run_checked(
            runner,
            "git",
            &[
                "clone",
                "--filter=blob:none",
                "https://github.com/pop-os/cosmic-greeter",
                src.to_string_lossy().as_ref(),
            ],
        )?;
    }
    // The package version usually carries a short commit. The blobless clone
    // keeps the full commit graph, so resolve and check it out directly. If the
    // cached clone does not know the commit yet, refresh all refs and retry.
    let src_arg = src.to_string_lossy().to_string();
    let checkout = runner.run("git", &["-C", &src_arg, "checkout", "-q", "-f", &commit])?;
    if !checkout.ok() {
        run_checked(runner, "git", &["-C", &src_arg, "fetch", "origin"])?;
        let checkout = runner.run("git", &["-C", &src_arg, "checkout", "-q", "-f", &commit])?;
        if !checkout.ok() {
            anyhow::bail!(
                "cosmic-greeter commit {commit} is not available from {}",
                src.display()
            );
        }
    }

    // Remove leftovers from an interrupted build so the patch check sees a
    // clean tree. Ignored build artifacts (target/) are preserved.
    run_checked(runner, "git", &["-C", &src_arg, "clean", "-fdq"])?;

    let patch_arg = patch.to_string_lossy().to_string();
    let check = runner.run("git", &["-C", &src_arg, "apply", "--check", &patch_arg])?;
    if !check.ok() {
        anyhow::bail!(
            "the Cutefish greeter patch does not apply to cosmic-greeter {commit}; rebase {} first",
            patch.display()
        );
    }
    run_checked(runner, "git", &["-C", &src_arg, "apply", &patch_arg])?;
    run_checked_in(
        runner,
        Some(&src),
        "cargo",
        &["build", "--release", "--locked"],
    )?;
    let binary = src.join("target/release/cosmic-greeter");
    if !binary.is_file() {
        anyhow::bail!("build produced no binary at {}", binary.display());
    }
    Ok(binary)
}

pub fn install(
    paths: &Paths,
    binary: &Path,
    system_root: &Path,
    commit: &str,
    dry_run: bool,
) -> Result<PathBuf> {
    if !binary.is_file() {
        anyhow::bail!("no built greeter at {}", binary.display());
    }
    let target = system_root.join("usr/bin/cosmic-greeter");
    let backup = system_root.join("usr/bin").join(BACKUP);
    if dry_run {
        return Ok(target);
    }
    if !super::system::is_root() {
        anyhow::bail!("installing the greeter needs root: sudo dream lock-screen install");
    }
    if target.is_file() && !backup.exists() {
        std::fs::copy(&target, &backup)
            .with_context(|| format!("backing up {}", target.display()))?;
    }
    let staged = target.with_extension("dream-os.new");
    std::fs::copy(binary, &staged)?;
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(&staged)?.permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&staged, permissions)?;
    std::fs::rename(&staged, &target)?;
    std::fs::create_dir_all(paths.dream_state())?;
    let marker = paths.dream_state().join("lock-screen.commit");
    std::fs::write(&marker, format!("{commit}\n"))?;
    // sudo runs install as root. Keep the marker readable/removable by the
    // invoking user so `dream lock-screen status/revert` work without sudo.
    if let Some((uid, gid)) = sudo_ids() {
        use std::os::unix::fs::chown;
        let _ = chown(paths.dream_state(), Some(uid), Some(gid));
        let _ = chown(&marker, Some(uid), Some(gid));
    }
    Ok(target)
}

fn sudo_ids() -> Option<(u32, u32)> {
    let uid = std::env::var("SUDO_UID").ok()?.parse().ok()?;
    let gid = std::env::var("SUDO_GID").ok()?.parse().ok()?;
    Some((uid, gid))
}

pub fn status(paths: &Paths, compat: &Compat, system_root: &Path) -> Status {
    let target = system_root.join("usr/bin/cosmic-greeter");
    let backup = system_root.join("usr/bin").join(BACKUP);
    let marker = paths.dream_state().join("lock-screen.commit");
    Status {
        source: compat.commit("cosmic-greeter").map(ToOwned::to_owned),
        version: compat
            .packages
            .get("cosmic-greeter")
            .map(|package| package.version.to_string()),
        installed: target.is_file().then(|| target.display().to_string()),
        backup: backup.is_file(),
        marker: std::fs::read_to_string(marker)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
    }
}

pub fn revert(paths: &Paths, system_root: &Path, dry_run: bool) -> Result<()> {
    if !super::system::is_root() && !dry_run {
        anyhow::bail!("restoring the greeter needs root: sudo dream lock-screen revert");
    }
    let target = system_root.join("usr/bin/cosmic-greeter");
    let backup = system_root.join("usr/bin").join(BACKUP);
    if !backup.is_file() {
        anyhow::bail!("no greeter backup at {}", backup.display());
    }
    if !dry_run {
        // Copying over the running greeter fails with "Text file busy";
        // stage the backup beside it and rename, as install does.
        let staged = target.with_extension("dream-os.new");
        std::fs::copy(&backup, &staged)
            .with_context(|| format!("staging {}", backup.display()))?;
        std::fs::rename(&staged, &target)?;
        let _ = std::fs::remove_file(paths.dream_state().join("lock-screen.commit"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compat::Compat;
    use crate::process::FakeRunner;
    use std::collections::BTreeMap;

    fn compat(commit: &str) -> Compat {
        let mut packages = BTreeMap::new();
        packages.insert(
            "cosmic-greeter".to_string(),
            crate::compat::PackageVersion {
                version: semver::Version::new(1, 12, 0),
                raw: format!("1.12.0~1~26.04~{commit}"),
                commit: Some(commit.to_string()),
            },
        );
        Compat {
            cosmic: packages.get("cosmic-greeter").cloned(),
            packages,
            config_versions: BTreeMap::new(),
            theme_bundles: false,
            background_layout: crate::compat::BackgroundLayout::PerMode,
            notes: Vec::new(),
        }
    }

    #[test]
    fn build_is_dry_run_safe() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let repo = tmp.path().join("repo");
        std::fs::create_dir_all(repo.join("patches")).unwrap();
        std::fs::write(repo.join(PATCH), "").unwrap();
        let binary = build(&paths, &compat("d01786a"), &repo, &FakeRunner::new(), true).unwrap();
        assert!(binary.ends_with("target/release/cosmic-greeter"));
        assert!(!paths.cache_home.exists());
    }

    #[test]
    fn status_reports_backup_and_marker() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let system_root = tmp.path().join("root");
        std::fs::create_dir_all(system_root.join("usr/bin")).unwrap();
        std::fs::write(system_root.join("usr/bin/cosmic-greeter"), "bin").unwrap();
        std::fs::write(system_root.join("usr/bin").join(BACKUP), "bak").unwrap();
        std::fs::create_dir_all(paths.dream_state()).unwrap();
        std::fs::write(paths.dream_state().join("lock-screen.commit"), "d01786a\n").unwrap();
        let status = status(&paths, &compat("d01786a"), &system_root);
        assert!(status.backup);
        assert_eq!(status.version.as_deref(), Some("1.12.0"));
        assert_eq!(status.marker.as_deref(), Some("d01786a"));
    }
}
