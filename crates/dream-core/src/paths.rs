use std::path::{Path, PathBuf};

/// All Dream OS paths, rooted at one home directory.
///
/// Tests use [`Paths::rooted`] with a temporary directory. Production code uses
/// [`Paths::real`], which honours the XDG environment variables.
fn sudo_user_home() -> Option<PathBuf> {
    if !crate::system::is_root() {
        return None;
    }
    let user = std::env::var("SUDO_USER").ok()?;
    if user.is_empty() || user == "root" {
        return None;
    }
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    passwd_home(&passwd, &user)
}

fn passwd_home(passwd: &str, user: &str) -> Option<PathBuf> {
    passwd.lines().find_map(|line| {
        let mut fields = line.split(':');
        if fields.next() != Some(user) {
            return None;
        }
        fields.next()?; // password
        fields.next()?; // uid
        fields.next()?; // gid
        fields.next()?; // gecos
        fields.next().map(PathBuf::from)
    })
}

#[derive(Clone, Debug)]
pub struct Paths {
    pub home: PathBuf,
    pub config_home: PathBuf,
    pub data_home: PathBuf,
    pub state_home: PathBuf,
    pub cache_home: PathBuf,
}

impl Paths {
    pub fn real() -> Self {
        // `sudo dream lock-screen install` resolves its build and state in the
        // invoking user's home, not root's. Other XDG overrides are ignored for
        // that case because sudo usually resets them to root's values.
        let sudo_home = sudo_user_home();
        let home = sudo_home
            .clone()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("/"));
        let xdg = |key: &str, fallback: &str| {
            if sudo_home.is_some() {
                home.join(fallback)
            } else {
                std::env::var_os(key)
                    .map(PathBuf::from)
                    .unwrap_or_else(|| home.join(fallback))
            }
        };
        let config_home = xdg("XDG_CONFIG_HOME", ".config");
        let data_home = xdg("XDG_DATA_HOME", ".local/share");
        let state_home = xdg("XDG_STATE_HOME", ".local/state");
        let cache_home = xdg("XDG_CACHE_HOME", ".cache");
        Self {
            home,
            config_home,
            data_home,
            state_home,
            cache_home,
        }
    }

    pub fn rooted(home: impl Into<PathBuf>) -> Self {
        let home = home.into();
        Self {
            config_home: home.join(".config"),
            data_home: home.join(".local/share"),
            state_home: home.join(".local/state"),
            cache_home: home.join(".cache"),
            home,
        }
    }

    /// Environment overrides for child processes so an alternate home is
    /// honored by `cosmic-settings`, `gsettings`, `flatpak`, and friends.
    pub fn xdg_env(&self) -> Vec<(String, String)> {
        vec![
            ("HOME".to_string(), self.home.display().to_string()),
            (
                "XDG_CONFIG_HOME".to_string(),
                self.config_home.display().to_string(),
            ),
            (
                "XDG_DATA_HOME".to_string(),
                self.data_home.display().to_string(),
            ),
            (
                "XDG_STATE_HOME".to_string(),
                self.state_home.display().to_string(),
            ),
            (
                "XDG_CACHE_HOME".to_string(),
                self.cache_home.display().to_string(),
            ),
        ]
    }

    pub fn cosmic(&self) -> PathBuf {
        self.config_home.join("cosmic")
    }

    pub fn dream_config(&self) -> PathBuf {
        self.config_home.join("dream-os")
    }

    pub fn dream_state(&self) -> PathBuf {
        self.data_home.join("dream-os")
    }

    pub fn backups(&self) -> PathBuf {
        self.dream_config().join("backups")
    }

    pub fn bin(&self) -> PathBuf {
        self.home.join(".local/bin")
    }

    pub fn units(&self) -> PathBuf {
        self.config_home.join("systemd/user")
    }

    pub fn icons(&self) -> PathBuf {
        self.data_home.join("icons")
    }

    pub fn applications(&self) -> PathBuf {
        self.data_home.join("applications")
    }

    pub fn backgrounds(&self) -> PathBuf {
        self.data_home.join("backgrounds/dream-os")
    }

    pub fn gtk(&self, major: u8) -> PathBuf {
        self.config_home.join(format!("gtk-{major}.0"))
    }

    pub fn environment_d(&self) -> PathBuf {
        self.config_home.join("environment.d")
    }

    pub fn autostart(&self) -> PathBuf {
        self.config_home.join("autostart")
    }

    /// The newest versioned directory for a COSMIC component, if one exists.
    ///
    /// COSMIC stores configuration as `~/.config/cosmic/<component>/vN`.
    /// Scanning instead of hardcoding `v1`/`v2` lets Dream OS follow COSMIC
    /// releases that bump the schema version.
    pub fn cosmic_component(&self, component: &str) -> Option<PathBuf> {
        let base = self.cosmic().join(component);
        if !base.is_dir() {
            return None;
        }
        newest_version_dir(&base)
    }

    pub fn cosmic_component_version(&self, component: &str) -> (PathBuf, u64) {
        let base = self.cosmic().join(component);
        let (dir, version) = newest_version_dir_with_number(&base);
        (dir, version)
    }
}

pub fn newest_version_dir(base: &Path) -> Option<PathBuf> {
    let (dir, _) = newest_version_dir_with_number(base);
    if dir == *base { None } else { Some(dir) }
}

pub fn newest_version_dir_with_number(base: &Path) -> (PathBuf, u64) {
    let mut best: Option<(u64, PathBuf)> = None;
    if let Ok(entries) = std::fs::read_dir(base) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Some(rest) = name.strip_prefix('v') else {
                continue;
            };
            let Ok(version) = rest.parse::<u64>() else {
                continue;
            };
            if entry.path().is_dir() && best.as_ref().is_none_or(|(v, _)| version > *v) {
                best = Some((version, entry.path()));
            }
        }
    }
    match best {
        Some((version, path)) => (path, version),
        None => (base.to_path_buf(), 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooted_paths_are_contained() {
        let paths = Paths::rooted("/tmp/dream-test");
        assert_eq!(
            paths.cosmic(),
            PathBuf::from("/tmp/dream-test/.config/cosmic")
        );
        assert_eq!(
            paths.units(),
            PathBuf::from("/tmp/dream-test/.config/systemd/user")
        );
    }

    #[test]
    fn newest_version_dir_picks_highest() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("v1")).unwrap();
        std::fs::create_dir_all(tmp.path().join("v12")).unwrap();
        std::fs::create_dir_all(tmp.path().join("v2")).unwrap();
        let (dir, version) = newest_version_dir_with_number(tmp.path());
        assert_eq!(version, 12);
        assert_eq!(dir, tmp.path().join("v12"));
    }

    #[test]
    fn finds_the_invoking_users_home_in_passwd() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\nricardo:x:1000:1000:Ricardo:/home/ricardo:/bin/bash\n";
        assert_eq!(
            passwd_home(passwd, "ricardo"),
            Some(PathBuf::from("/home/ricardo"))
        );
        assert_eq!(passwd_home(passwd, "missing"), None);
    }

    #[test]
    fn missing_component_is_none() {
        let paths = Paths::rooted("/tmp/dream-test");
        assert!(paths.cosmic_component("does.not.Exist").is_none());
    }
}
