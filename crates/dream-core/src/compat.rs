use std::collections::BTreeMap;

use anyhow::Result;
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::paths::{Paths, newest_version_dir_with_number};
use crate::process::Runner;

/// A distro package version with the COSMIC source commit when it is encoded
/// in the package version (Pop!_OS does this).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageVersion {
    pub version: Version,
    pub raw: String,
    pub commit: Option<String>,
}

impl PackageVersion {
    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        if raw.is_empty() {
            return None;
        }

        // Strip a Debian epoch (`1:`) and use the first `~`/`-` segment as the
        // semantic version. Pop!_OS uses `1.12.0~build~26.04~commit`.
        let without_epoch = raw.split_once(':').map_or(raw, |(_, rest)| rest);
        let first = without_epoch
            .split(['~', '-'])
            .next()
            .unwrap_or(without_epoch);
        let version = parse_semver(first)?;

        let commit = without_epoch
            .split(['~', '-', '+'])
            .filter(|part| {
                let len = part.len();
                (7..=40).contains(&len)
                    && part.chars().all(|c| c.is_ascii_hexdigit())
                    && part.chars().any(|c| c.is_ascii_alphabetic())
            })
            .last()
            .map(ToOwned::to_owned);

        Some(Self {
            version,
            raw: raw.to_string(),
            commit,
        })
    }

    pub fn matches_commit_prefix(&self, prefix: &str) -> bool {
        self.commit
            .as_deref()
            .is_some_and(|commit| commit.starts_with(prefix))
    }
}

fn parse_semver(value: &str) -> Option<Version> {
    if let Ok(version) = Version::parse(value) {
        return Some(version);
    }
    let mut parts = value.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    Some(Version::new(major, minor, patch))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundLayout {
    /// COSMIC 1.12+ stores separate dark/light backgrounds.
    PerMode,
    /// Older COSMIC releases use one `CosmicBackground` component.
    Legacy,
}

#[derive(Clone, Debug)]
pub struct Compat {
    pub cosmic: Option<PackageVersion>,
    pub packages: BTreeMap<String, PackageVersion>,
    pub config_versions: BTreeMap<String, (u64, std::path::PathBuf)>,
    pub theme_bundles: bool,
    pub background_layout: BackgroundLayout,
    pub notes: Vec<String>,
}

impl Compat {
    pub fn detect(paths: &Paths, runner: &dyn Runner) -> Self {
        let packages = [
            "cosmic-panel",
            "cosmic-comp",
            "cosmic-launcher",
            "cosmic-app-library",
            "cosmic-greeter",
            "cosmic-session",
            "cosmic-settings",
        ];

        let mut detected = BTreeMap::new();
        let mut notes = Vec::new();
        for package in packages {
            if let Some(version) = query_package(runner, package) {
                detected.insert(package.to_string(), version);
            }
        }

        if detected.is_empty() {
            if let Some(version) = query_cosmic_settings(runner) {
                notes.push("detected COSMIC from cosmic-settings --version".to_string());
                detected.insert("cosmic-settings".to_string(), version);
            }
        }

        let cosmic = detected
            .get("cosmic-panel")
            .or_else(|| detected.get("cosmic-comp"))
            .or_else(|| detected.get("cosmic-settings"))
            .cloned();

        let config_versions = scan_config_versions(paths);
        let theme_bundles = scan_theme_bundles(paths);
        let background_layout = if paths
            .cosmic()
            .join("com.system76.CosmicBackground.Dark")
            .exists()
            || paths
                .cosmic()
                .join("com.system76.CosmicBackground.Light")
                .exists()
        {
            BackgroundLayout::PerMode
        } else {
            BackgroundLayout::Legacy
        };

        Self {
            cosmic,
            packages: detected,
            config_versions,
            theme_bundles,
            background_layout,
            notes,
        }
    }

    pub fn version(&self) -> Option<&Version> {
        self.cosmic.as_ref().map(|package| &package.version)
    }

    pub fn at_least(&self, major: u64, minor: u64) -> bool {
        self.version().is_some_and(|version| {
            version.major > major || (version.major == major && version.minor >= minor)
        })
    }

    pub fn component_dir(&self, component: &str) -> Option<std::path::PathBuf> {
        self.config_versions
            .get(component)
            .map(|(_, path)| path.clone())
    }

    pub fn background_component(&self, mode: &str) -> String {
        match self.background_layout {
            BackgroundLayout::PerMode => {
                format!("com.system76.CosmicBackground.{}", title_case(mode))
            }
            BackgroundLayout::Legacy => "com.system76.CosmicBackground".to_string(),
        }
    }

    /// The source commit for a component, used to fetch the exact upstream
    /// source for a patch instead of hardcoding a release commit.
    pub fn commit(&self, component: &str) -> Option<&str> {
        if let Some(package) = self.packages.get(component) {
            return package.commit.as_deref();
        }
        let prefix = format!("{component}.");
        self.packages
            .iter()
            .find(|(name, _)| name.starts_with(&prefix))
            .and_then(|(_, package)| package.commit.as_deref())
    }

    /// A compact compatibility fingerprint for logs and doctor output.
    pub fn summary(&self) -> String {
        let version = self
            .cosmic
            .as_ref()
            .map(|package| package.version.to_string())
            .unwrap_or_else(|| "unknown".to_string());
        let commit = self
            .cosmic
            .as_ref()
            .and_then(|package| package.commit.as_deref())
            .unwrap_or("-");
        format!(
            "cosmic {version} ({commit}), configs {}, bundles {}, backgrounds {:?}",
            self.config_versions.len(),
            self.theme_bundles,
            self.background_layout
        )
    }
}

fn title_case(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn query_package(runner: &dyn Runner, package: &str) -> Option<PackageVersion> {
    if runner.which("dpkg-query").is_some() {
        if let Ok(output) = runner.run("dpkg-query", &["-W", "-f=${Version}", package]) {
            if output.ok() {
                if let Some(version) = PackageVersion::parse(&output.stdout) {
                    return Some(version);
                }
            }
        }
    }

    if runner.which("rpm").is_some() {
        if let Ok(output) = runner.run("rpm", &["-q", "--qf", "%{VERSION}-%{RELEASE}", package]) {
            if output.ok() {
                if let Some(version) = PackageVersion::parse(&output.stdout) {
                    return Some(version);
                }
            }
        }
    }

    if runner.which("pacman").is_some() {
        if let Ok(output) = runner.run("pacman", &["-Q", package]) {
            if output.ok() {
                let version = output.stdout.split_whitespace().nth(1).unwrap_or_default();
                if let Some(version) = PackageVersion::parse(version) {
                    return Some(version);
                }
            }
        }
    }

    None
}

fn query_cosmic_settings(runner: &dyn Runner) -> Option<PackageVersion> {
    let output = runner.run("cosmic-settings", &["--version"]).ok()?;
    if !output.ok() {
        return None;
    }
    let token = output
        .stdout
        .split_whitespace()
        .find(|token| token.chars().next().is_some_and(|c| c.is_ascii_digit()))?;
    PackageVersion::parse(token)
}

fn scan_config_versions(paths: &Paths) -> BTreeMap<String, (u64, std::path::PathBuf)> {
    let mut versions = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(paths.cosmic()) else {
        return versions;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !entry.path().is_dir() || name.ends_with(".bak") {
            continue;
        }
        let (dir, version) = newest_version_dir_with_number(&entry.path());
        if dir != entry.path() {
            versions.insert(name, (version, dir));
        }
    }
    versions
}

fn scan_theme_bundles(paths: &Paths) -> bool {
    let Ok(entries) = std::fs::read_dir(paths.cosmic()) else {
        return false;
    };
    entries.flatten().any(|entry| {
        entry
            .file_name()
            .to_string_lossy()
            .starts_with("com.system76.CosmicThemeBundle.")
            || entry
                .file_name()
                .to_string_lossy()
                .contains("CosmicThemeBundle")
    })
}

pub fn supported_cosmic() -> (u64, u64) {
    // The declared floor. Newer releases are handled by capability discovery,
    // not by adding a new hardcoded maximum.
    (1, 11)
}

pub fn require_supported(compat: &Compat) -> Result<()> {
    let Some(version) = compat.version() else {
        anyhow::bail!(
            "could not detect COSMIC. Install cosmic-panel/cosmic-settings or run from a COSMIC session."
        );
    };
    let (major, minor) = supported_cosmic();
    if version.major < major || (version.major == major && version.minor < minor) {
        anyhow::bail!(
            "COSMIC {version} is older than the supported floor {major}.{minor}; refusing to write"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::{FakeRunner, Output};

    fn runner_with_panel(raw: &str) -> FakeRunner {
        FakeRunner::new()
            .with_binary("dpkg-query", "/usr/bin/dpkg-query")
            .with(
                "dpkg-query",
                &["-W", "-f=${Version}", "cosmic-panel"],
                Output::success(raw),
            )
    }

    #[test]
    fn parses_pop_package_version_and_commit() {
        let version = PackageVersion::parse("1.12.0~1795553130~26.04~7e3dc12").unwrap();
        assert_eq!(version.version, Version::new(1, 12, 0));
        assert_eq!(version.commit.as_deref(), Some("7e3dc12"));
    }

    #[test]
    fn parses_two_component_version() {
        let version = PackageVersion::parse("0.1~1795208846~26.04~0681eaf").unwrap();
        assert_eq!(version.version, Version::new(0, 1, 0));
        assert_eq!(version.commit.as_deref(), Some("0681eaf"));
    }

    #[test]
    fn ignores_build_numbers_as_commits() {
        let version = PackageVersion::parse("1.12.0~1795553130~26.04").unwrap();
        assert_eq!(version.commit, None);
    }

    #[test]
    fn detects_version_from_fake_runner() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let compat = Compat::detect(&paths, &runner_with_panel("1.12.0~1~26.04~d95cb7a\n"));
        assert_eq!(compat.version(), Some(&Version::new(1, 12, 0)));
        assert_eq!(compat.commit("cosmic-panel"), Some("d95cb7a"));
        assert!(compat.at_least(1, 12));
        assert!(!compat.at_least(1, 13));
    }

    #[test]
    fn discovers_newest_config_version() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicTk/v1")).unwrap();
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicTk/v7")).unwrap();
        let compat = Compat::detect(&paths, &FakeRunner::new());
        assert_eq!(
            compat.component_dir("com.system76.CosmicTk"),
            Some(paths.cosmic().join("com.system76.CosmicTk/v7"))
        );
    }

    #[test]
    fn detects_per_mode_backgrounds() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        std::fs::create_dir_all(paths.cosmic().join("com.system76.CosmicBackground.Dark/v1"))
            .unwrap();
        let compat = Compat::detect(&paths, &FakeRunner::new());
        assert_eq!(compat.background_layout, BackgroundLayout::PerMode);
        assert_eq!(
            compat.background_component("light"),
            "com.system76.CosmicBackground.Light"
        );
    }
}
