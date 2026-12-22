use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::atomic::write_if_changed;
use crate::compat::Compat;
use crate::paths::Paths;
use crate::process::Runner;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Tokens {
    pub fonts: Fonts,
    pub radius: Radius,
    pub panel: Panel,
    pub dock: Dock,
    pub cursor: Cursor,
    pub icon_theme: String,
    pub header_size: String,
    pub density: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Fonts {
    pub ui_family: String,
    pub ui_size: f64,
    pub mono_family: String,
    pub mono_size: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Radius {
    pub xs: u32,
    pub s: u32,
    pub m: u32,
    pub l: u32,
    pub xl: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Panel {
    pub size: String,
    pub opacity: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Dock {
    pub size: String,
    pub radius: u32,
    pub opacity: f64,
    pub margin: u32,
    pub padding: u32,
    pub handle: u32,
    pub handle_patched: u32,
    pub spacing: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Cursor {
    pub theme: String,
    pub size: u32,
}

impl Default for Tokens {
    fn default() -> Self {
        Self {
            fonts: Fonts::default(),
            radius: Radius::default(),
            panel: Panel::default(),
            dock: Dock::default(),
            cursor: Cursor::default(),
            icon_theme: "DreamOS".to_string(),
            header_size: "Compact".to_string(),
            density: "Standard".to_string(),
        }
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            ui_family: "SF Pro Text".to_string(),
            ui_size: 10.5,
            mono_family: "JetBrainsMono Nerd Font".to_string(),
            mono_size: 10.5,
        }
    }
}

impl Default for Radius {
    fn default() -> Self {
        Self {
            xs: 8,
            s: 10,
            m: 12,
            l: 14,
            xl: 160,
        }
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            size: "XS".to_string(),
            opacity: 1.0,
        }
    }
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            size: "L".to_string(),
            radius: 12,
            opacity: 0.5,
            margin: 4,
            padding: 8,
            handle: 8,
            handle_patched: 16,
            spacing: 8,
        }
    }
}

impl Default for Cursor {
    fn default() -> Self {
        Self {
            theme: "Vimix-cursors".to_string(),
            size: 24,
        }
    }
}

impl Tokens {
    pub fn config_path(paths: &Paths) -> PathBuf {
        paths.dream_config().join("dream.toml")
    }

    pub fn load(paths: &Paths) -> Result<Self> {
        let path = Self::config_path(paths);
        let mut tokens = match std::fs::read_to_string(&path) {
            Ok(text) => {
                toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(err) => return Err(err.into()),
        };
        if let Ok(theme) = std::fs::read_to_string(paths.dream_state().join("icon-theme")) {
            let theme = theme.trim().trim_matches('"');
            if !theme.is_empty() {
                tokens.icon_theme = theme.to_string();
            }
        }
        Ok(tokens)
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        let path = Self::config_path(paths);
        let text = toml::to_string_pretty(self)?;
        write_if_changed(&path, text)?;
        Ok(())
    }

    /// Pick the bundled Inter/JetBrains fallback when SF Pro/SF Mono are not
    /// installed. This is the Rust equivalent of the old fc-list probe.
    pub fn with_font_fallback(mut self, runner: &dyn Runner) -> Self {
        if let Ok(output) = runner.run("fc-list", &[]) {
            if output.ok() {
                let list = output.stdout.to_lowercase();
                if !list.contains("sf pro text") && list.contains("inter") {
                    self.fonts.ui_family = "Inter".to_string();
                }
                if !list.contains("sf mono") && list.contains("jetbrainsmono nerd") {
                    self.fonts.mono_family = "JetBrainsMono Nerd Font".to_string();
                }
            }
        }
        self
    }

    pub fn dock_handle(&self, paths: &Paths) -> u32 {
        if paths.bin().join("cosmic-panel").is_file() {
            self.dock.handle_patched
        } else {
            self.dock.handle
        }
    }

    pub fn render_corner_radii(&self) -> String {
        format!(
            "(\n    radius_0: (0.0, 0.0, 0.0, 0.0),\n    radius_xs: ({xs}.0, {xs}.0, {xs}.0, {xs}.0),\n    radius_s: ({s}.0, {s}.0, {s}.0, {s}.0),\n    radius_m: ({m}.0, {m}.0, {m}.0, {m}.0),\n    radius_l: ({l}.0, {l}.0, {l}.0, {l}.0),\n    radius_xl: ({xl}.0, {xl}.0, {xl}.0, {xl}.0),\n)\n",
            xs = self.radius.xs,
            s = self.radius.s,
            m = self.radius.m,
            l = self.radius.l,
            xl = self.radius.xl
        )
    }

    pub fn render_font(family: &str, size: f64) -> String {
        let _ = size;
        format!(
            "(\n    family: \"{family}\",\n    weight: Normal,\n    stretch: Normal,\n    style: Normal,\n)\n"
        )
    }

    pub fn render_tk_fonts(&self) -> [(PathBuf, String); 2] {
        [
            (
                PathBuf::from("interface_font"),
                Self::render_font(&self.fonts.ui_family, self.fonts.ui_size),
            ),
            (
                PathBuf::from("monospace_font"),
                Self::render_font(&self.fonts.mono_family, self.fonts.mono_size),
            ),
        ]
    }

    /// Write the resolved theme font/icon fields and corner radii.
    pub fn apply_resolved(
        &self,
        paths: &Paths,
        compat: &Compat,
        dry_run: bool,
    ) -> Result<Vec<PathBuf>> {
        let mut changed = Vec::new();
        let radii = self.render_corner_radii();
        let ui = Self::render_font(&self.fonts.ui_family, self.fonts.ui_size);
        let mono = Self::render_font(&self.fonts.mono_family, self.fonts.mono_size);
        let icon = format!("\"{}\"\n", self.icon_theme);

        for mode in ["Dark", "Light"] {
            let component = format!("com.system76.CosmicTheme.{mode}");
            let Some(dir) = compat
                .component_dir(&component)
                .or_else(|| paths.cosmic_component(&component))
            else {
                continue;
            };
            for (name, content) in [
                ("corner_radii", radii.as_str()),
                ("font", ui.as_str()),
                ("mono_font", mono.as_str()),
                ("icon_theme", icon.as_str()),
            ] {
                let path = dir.join(name);
                if dry_run {
                    changed.push(path);
                } else if write_if_changed(&path, content)? {
                    changed.push(path);
                }
            }
        }

        let Some(tk) = paths.cosmic_component("com.system76.CosmicTk") else {
            return Ok(changed);
        };
        for (name, content) in [
            ("header_size", format!("{}\n", self.header_size)),
            ("interface_density", format!("{}\n", self.density)),
            ("icon_theme", icon.clone()),
            ("apply_theme_global", "true\n".to_string()),
            ("interface_font", ui),
            ("monospace_font", mono),
        ] {
            let path = tk.join(name);
            if dry_run {
                changed.push(path);
            } else if write_if_changed(&path, content)? {
                changed.push(path);
            }
        }
        Ok(changed)
    }

    pub fn import_themes(&self, runner: &dyn Runner, repo: &Path) -> Result<()> {
        let dark = repo.join("configs/cosmic/dream-os-dark.ron");
        let light = repo.join("configs/cosmic/dream-os-light.ron");
        if !dark.is_file() || !light.is_file() {
            anyhow::bail!(
                "theme seeds not found under {}",
                repo.join("configs/cosmic").display()
            );
        }
        crate::process::run_checked(
            runner,
            "cosmic-settings",
            &["appearance", "import", dark.to_string_lossy().as_ref()],
        )?;
        crate::process::run_checked(
            runner,
            "cosmic-settings",
            &["appearance", "import", light.to_string_lossy().as_ref()],
        )?;
        Ok(())
    }
}

pub fn load_or_default(paths: &Paths) -> Tokens {
    Tokens::load(paths).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_tokens_match_cutefish_scale() {
        let tokens = Tokens::default();
        assert_eq!(tokens.radius.xs, 8);
        assert_eq!(tokens.radius.l, 14);
        assert_eq!(tokens.dock.handle, 8);
    }

    #[test]
    fn radii_render_parses_as_ron() {
        let text = Tokens::default().render_corner_radii();
        let value: ron::Value = ron::from_str(&text).unwrap();
        assert!(matches!(value, ron::Value::Map(_)));
    }

    #[test]
    fn tokens_round_trip_toml() {
        let tokens = Tokens::default();
        let text = toml::to_string_pretty(&tokens).unwrap();
        let parsed: Tokens = toml::from_str(&text).unwrap();
        assert_eq!(parsed.radius.m, 12);
        assert_eq!(parsed.fonts.ui_family, "SF Pro Text");
    }

    #[test]
    fn font_fallback_prefers_bundled_inter() {
        use crate::process::{FakeRunner, Output};
        let runner = FakeRunner::new()
            .with_binary("fc-list", "/usr/bin/fc-list")
            .with(
                "fc-list",
                &[],
                Output::success("Inter:style=Regular\nJetBrainsMono Nerd Font:style=Regular\n"),
            );
        let tokens = Tokens::default().with_font_fallback(&runner);
        assert_eq!(tokens.fonts.ui_family, "Inter");
        assert_eq!(tokens.fonts.mono_family, "JetBrainsMono Nerd Font");
    }

    #[test]
    fn icon_theme_override_wins() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(tmp.path());
        std::fs::create_dir_all(paths.dream_state()).unwrap();
        std::fs::write(paths.dream_state().join("icon-theme"), "Custom\n").unwrap();
        let tokens = Tokens::load(&paths).unwrap();
        assert_eq!(tokens.icon_theme, "Custom");
    }
}
