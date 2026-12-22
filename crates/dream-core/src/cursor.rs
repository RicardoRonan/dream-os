use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::atomic::write_if_changed;
use crate::paths::Paths;

const ALIASES: &[(&str, &str)] = &[
    ("dnd-link", "link"),
    ("ew-resize", "size_hor"),
    ("ns-resize", "size_ver"),
    ("bd_double_arrow", "size_bdiag"),
    ("fd_double_arrow", "size_fdiag"),
    ("cross_reverse", "crosshair"),
    ("diamond_cross", "crosshair"),
    ("tcross", "crosshair"),
    ("top_left_arrow", "left_ptr"),
    ("question-pointer", "help"),
];

pub fn sync(paths: &Paths, theme: &str, dry_run: bool) -> Result<usize> {
    let xcursor_root = paths.home.join(".icons");
    let existing = xcursor_root.join(theme);
    let source = if existing.is_dir() && !existing.is_symlink() {
        existing.clone()
    } else {
        let candidates = [
            paths.icons().join(theme),
            PathBuf::from("/usr/share/icons").join(theme),
        ];
        candidates
            .into_iter()
            .find(|path| path.join("cursors").is_dir())
            .with_context(|| format!("cursor theme not found: {theme}"))?
    };

    if !dry_run {
        std::fs::create_dir_all(&xcursor_root)?;
        if existing.symlink_metadata().is_ok() || existing.exists() {
            if existing.is_symlink()
                && std::fs::read_link(&existing).ok().as_deref() != Some(&source)
            {
                std::fs::remove_file(&existing)?;
            }
        }
        if !existing.exists() {
            std::os::unix::fs::symlink(&source, &existing)?;
        }
        let default = xcursor_root.join("default");
        std::fs::create_dir_all(&default)?;
        let cursors = default.join("cursors");
        if !cursors.exists() {
            std::os::unix::fs::symlink(source.join("cursors"), cursors)?;
        }
        write_if_changed(
            &default.join("index.theme"),
            format!("[Icon Theme]\nInherits={theme}\n"),
        )?;
        write_if_changed(
            &default.join("cursor.theme"),
            format!("[Icon Theme]\nInherits={theme}\n"),
        )?;
    }

    Ok(if dry_run {
        0
    } else {
        add_aliases(&source.join("cursors"))?
    })
}

fn add_aliases(cursors: &Path) -> Result<usize> {
    let mut added = 0;
    for (alias, target) in ALIASES {
        let target = cursors.join(target);
        let alias = cursors.join(alias);
        if !target.exists() || alias.exists() || alias.is_symlink() {
            continue;
        }
        std::os::unix::fs::symlink(target.file_name().unwrap_or_default(), &alias)?;
        added += 1;
    }
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_theme_and_adds_aliases() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        let cursors = paths.icons().join("Test/cursors");
        std::fs::create_dir_all(&cursors).unwrap();
        for name in ["link", "size_hor", "size_ver", "left_ptr", "help"] {
            std::fs::write(cursors.join(name), "").unwrap();
        }
        let added = sync(&paths, "Test", false).unwrap();
        assert!(added >= 3);
        assert!(tmp.path().join(".icons/Test").is_symlink());
        assert!(cursors.join("dnd-link").is_symlink());
        assert!(cursors.join("ew-resize").is_symlink());
    }

    #[test]
    fn missing_theme_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        assert!(sync(&paths, "Nope", false).is_err());
    }
}
