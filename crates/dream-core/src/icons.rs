use std::path::{Path, PathBuf};

use cosmic_freedesktop_icons::lookup;

/// Look up an icon using the same freedesktop implementation COSMIC uses.
pub fn find(name: &str, theme: Option<&str>, size: Option<u16>) -> Option<PathBuf> {
    let mut builder = lookup(name);
    if let Some(theme) = theme {
        builder = builder.with_theme(theme);
    }
    if let Some(size) = size {
        builder = builder.with_size(size);
    }
    builder.find()
}

pub fn find_in(
    name: &str,
    theme: Option<&str>,
    size: Option<u16>,
    extra_paths: &[PathBuf],
) -> Option<PathBuf> {
    let mut builder = lookup(name);
    if let Some(theme) = theme {
        builder = builder.with_theme(theme);
    }
    if let Some(size) = size {
        builder = builder.with_size(size);
    }
    if !extra_paths.is_empty() {
        builder = builder.with_extra_paths(extra_paths);
    }
    builder.find()
}

pub fn path_exists(path: &Path) -> bool {
    path.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_an_icon_in_a_temp_theme() {
        let tmp = tempfile::tempdir().unwrap();
        let theme = tmp.path().join("TestTheme");
        std::fs::create_dir_all(theme.join("scalable/apps")).unwrap();
        std::fs::write(theme.join("scalable/apps/firefox.svg"), "<svg/>").unwrap();
        std::fs::write(
            theme.join("index.theme"),
            "[Icon Theme]\nName=TestTheme\nDirectories=scalable/apps\n\n[scalable/apps]\nSize=64\nType=Scalable\nContext=Applications\n",
        )
        .unwrap();

        let found = find_in(
            "firefox",
            Some("TestTheme"),
            Some(64),
            &[tmp.path().to_path_buf()],
        );
        assert_eq!(found, Some(theme.join("scalable/apps/firefox.svg")));
    }
}
