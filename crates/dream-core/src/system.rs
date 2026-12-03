use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::atomic::write_if_changed;

pub const BT_RULE: &str = "50-bluetooth-no-autosuspend.rules";
pub const BT_VENDOR: &str = "8087";
pub const BT_PRODUCT: &str = "0026";

pub fn is_root() -> bool {
    // SAFETY: geteuid has no preconditions and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

pub fn bt_rule_contents() -> String {
    format!(
        "# Dream OS - keep the Intel AX201 Bluetooth adapter out of USB autosuspend.\n\
         ACTION==\"add\", SUBSYSTEM==\"usb\", ATTR{{idVendor}}==\"{BT_VENDOR}\", ATTR{{idProduct}}==\"{BT_PRODUCT}\", TEST==\"power/control\", ATTR{{power/control}}=\"on\"\n"
    )
}

pub fn install_bt_rule(root: &Path, dry_run: bool) -> Result<PathBuf> {
    let path = root.join("etc/udev/rules.d").join(BT_RULE);
    if !dry_run {
        write_if_changed(&path, bt_rule_contents())?;
        let _ = std::process::Command::new("udevadm")
            .args(["control", "--reload-rules"])
            .status();
        let _ = std::process::Command::new("udevadm")
            .args(["trigger"])
            .status();
    }
    Ok(path)
}

pub fn remove_bt_rule(root: &Path) -> Result<()> {
    let path = root.join("etc/udev/rules.d").join(BT_RULE);
    crate::atomic::remove_path_if_exists(&path)?;
    let _ = std::process::Command::new("udevadm")
        .args(["control", "--reload-rules"])
        .status();
    Ok(())
}

pub fn fix_login(root: &Path, dry_run: bool) -> Result<bool> {
    let greeter = root.join("usr/lib/systemd/system/cosmic-greeter.service");
    if !greeter.is_file() {
        anyhow::bail!("{} not found; is COSMIC installed?", greeter.display());
    }
    let link = root.join("etc/systemd/system/display-manager.service");
    if link.exists() || std::fs::symlink_metadata(&link).is_ok() {
        return Ok(false);
    }
    if !dry_run {
        if let Some(parent) = link.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::os::unix::fs::symlink(&greeter, &link)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_targets_the_ax201_and_restores_power() {
        let rule = bt_rule_contents();
        assert!(rule.contains("idVendor"));
        assert!(rule.contains(BT_VENDOR));
        assert!(rule.contains("power/control"));
    }

    #[test]
    fn installs_into_a_rooted_tree() {
        let tmp = tempfile::tempdir().unwrap();
        let path = install_bt_rule(tmp.path(), false).unwrap();
        assert!(path.is_file());
        remove_bt_rule(tmp.path()).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn fix_login_is_idempotent() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("usr/lib/systemd/system")).unwrap();
        std::fs::write(
            tmp.path()
                .join("usr/lib/systemd/system/cosmic-greeter.service"),
            "[Unit]\n",
        )
        .unwrap();
        assert!(fix_login(tmp.path(), false).unwrap());
        assert!(!fix_login(tmp.path(), false).unwrap());
    }
}
