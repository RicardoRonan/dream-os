use anyhow::Result;

use crate::ron_merge;

/// The two wings of a COSMIC panel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PanelLayout {
    pub left: Vec<String>,
    pub right: Vec<String>,
}

impl PanelLayout {
    pub fn new(
        left: impl IntoIterator<Item = impl Into<String>>,
        right: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            left: left.into_iter().map(Into::into).collect(),
            right: right.into_iter().map(Into::into).collect(),
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let value: Option<(Vec<String>, Vec<String>)> = ron_merge::parse_typed(text).ok()?;
        let (left, right) = value?;
        Some(Self { left, right })
    }

    pub fn render(&self) -> Result<String> {
        ron_merge::to_string_pretty(&Some((self.left.clone(), self.right.clone())))
    }

    /// Merge Dream OS's managed applets into an existing layout without
    /// deleting applets the user added themselves.
    ///
    /// `available` is a capability check (usually a desktop-entry lookup).
    pub fn merge(
        existing: Option<&Self>,
        desired: &Self,
        available: impl Fn(&str) -> bool,
    ) -> Self {
        let existing = existing.cloned().unwrap_or_default();

        let left = merge_side(&existing.left, &desired.left, &available);
        let right = merge_side(&existing.right, &desired.right, &available);
        Self { left, right }
    }
}

fn merge_side(
    existing: &[String],
    desired: &[String],
    available: &impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();

    // Keep applets Dream OS does not manage; this is the critical
    // "do not break the user's panel" rule.
    for item in existing {
        if !is_managed(item) && !result.contains(item) {
            result.push(item.clone());
        }
    }

    // Then lay out the managed applets in the intended order.
    for item in desired {
        if available(item) && !result.contains(item) {
            result.push(item.clone());
        }
    }

    result
}

/// Every applet Dream OS knows how to place. Unknown applets are user-owned
/// and are never removed by a merge.
pub fn is_managed(id: &str) -> bool {
    matches!(
        id,
        "dev.cappsy.CosmicExtAppletLogoMenu"
            | "com.github.sammyfischer.ActiveWindowApplet"
            | "com.system76.CosmicPanelWorkspacesButton"
            | "io.github.cosmic_utils.weather-applet"
            | "com.system76.CosmicAppletStatusArea"
            | "io.github.marcelogomes90.cosmic-ext-applet-status-hub"
            | "io.github.marcelogomes90.cosmic-ext-applet-clip-keep"
            | "io.github.DrakRosmann.CosmicExtAppletQuickSettings"
            | "com.system76.CosmicAppletBattery"
            | "com.system76.CosmicAppletNetwork"
            | "com.system76.CosmicAppletBluetooth"
            | "com.system76.CosmicAppletAudio"
            | "com.system76.CosmicAppletNotifications"
            | "com.system76.CosmicAppletTime"
            | "com.system76.CosmicPanelAppButton"
            | "com.system76.CosmicAppList"
            | "com.system76.CosmicAppletMinimize"
    )
}

/// The right-hand layout changes when Quick Settings is installed: it owns the
/// status cluster and notification centre, so the individual stock applets are
/// not duplicated.
pub fn desired_right(status: &str, clip_keep: bool, quick_settings: bool) -> Vec<String> {
    let mut right = vec![status.to_string()];
    if clip_keep {
        right.push("io.github.marcelogomes90.cosmic-ext-applet-clip-keep".to_string());
    }
    if quick_settings {
        right.push("io.github.DrakRosmann.CosmicExtAppletQuickSettings".to_string());
    } else {
        right.extend(
            [
                "com.system76.CosmicAppletBattery",
                "com.system76.CosmicAppletNetwork",
                "com.system76.CosmicAppletBluetooth",
                "com.system76.CosmicAppletAudio",
                "com.system76.CosmicAppletNotifications",
            ]
            .into_iter()
            .map(str::to_string),
        );
    }
    right.push("com.system76.CosmicAppletTime".to_string());
    right
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_available(_: &str) -> bool {
        true
    }

    #[test]
    fn round_trips_ron() {
        let layout = PanelLayout::new(["a"], ["b", "c"]);
        let text = layout.render().unwrap();
        assert_eq!(PanelLayout::parse(&text), Some(layout));
    }

    #[test]
    fn preserves_unknown_applets() {
        let existing = PanelLayout::new(
            ["user.applet", "com.system76.CosmicAppletTime"],
            Vec::<String>::new(),
        );
        let desired = PanelLayout::new(
            ["dev.cappsy.CosmicExtAppletLogoMenu"],
            ["com.system76.CosmicAppletTime"],
        );
        let merged = PanelLayout::merge(Some(&existing), &desired, all_available);
        assert!(merged.left.contains(&"user.applet".to_string()));
        assert!(
            merged
                .left
                .contains(&"dev.cappsy.CosmicExtAppletLogoMenu".to_string())
        );
        assert_eq!(merged.right, vec!["com.system76.CosmicAppletTime"]);
    }

    #[test]
    fn skips_unavailable_applets() {
        let desired = PanelLayout::new(
            ["missing", "dev.cappsy.CosmicExtAppletLogoMenu"],
            ["com.system76.CosmicAppletTime"],
        );
        let merged = PanelLayout::merge(None, &desired, |id| id != "missing");
        assert_eq!(
            merged.left,
            vec!["dev.cappsy.CosmicExtAppletLogoMenu".to_string()]
        );
    }

    #[test]
    fn merge_is_idempotent() {
        let desired = PanelLayout::new(["a"], ["b"]);
        let first = PanelLayout::merge(None, &desired, all_available);
        let second = PanelLayout::merge(Some(&first), &desired, all_available);
        assert_eq!(first, second);
    }
}
