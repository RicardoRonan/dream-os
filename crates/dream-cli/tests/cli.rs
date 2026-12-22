use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// A `dpkg-query` that reports COSMIC 1.12.0, so the commands that refuse to
/// run without COSMIC also work on CI runners.
const FAKE_DPKG_QUERY: &str = r#"#!/bin/sh
case "$*" in *cosmic*) printf '1.12.0~1764000000~24.04~d01786a'; exit 0 ;; esac
[ -x /usr/bin/dpkg-query ] && exec /usr/bin/dpkg-query "$@"
exit 1
"#;

/// Lives outside the test home, so the "writes nothing" checks still see an
/// empty home.
fn fake_bin() -> &'static Path {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let name = format!("dream-cli-test-bin-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("dpkg-query");
        std::fs::write(&script, FAKE_DPKG_QUERY).unwrap();
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(&script, mode).unwrap();
        dir
    })
}

fn run(home: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_dream"))
        .arg("--home")
        .arg(home)
        .arg("--repo")
        .arg(repo())
        .args(args)
        .env("PATH", format!("{}:/usr/bin:/bin", fake_bin().display()))
        .output()
        .unwrap()
}

fn stdout(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn help_lists_the_control_plane() {
    let output = Command::new(env!("CARGO_BIN_EXE_dream"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("doctor"));
    assert!(text.contains("appearance"));
    assert!(text.contains("patches"));
}

#[test]
fn compat_detects_cosmic_without_writing() {
    let home = tempfile::tempdir().unwrap();
    let output = run(home.path(), &["compat"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("cosmic"));
}

#[test]
fn identity_install_is_confined_to_the_temp_home() {
    let home = tempfile::tempdir().unwrap();
    let dot_cosmic = home.path().join(".config/cosmic");
    std::fs::create_dir_all(dot_cosmic.join("com.system76.CosmicBackground.Dark/v1")).unwrap();
    std::fs::create_dir_all(dot_cosmic.join("com.system76.CosmicBackground.Light/v1")).unwrap();

    let output = run(home.path(), &["install", "identity"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        home.path()
            .join(".local/share/backgrounds/dream-os/dream-os-dark.png")
            .is_file()
    );
    let background = dot_cosmic.join("com.system76.CosmicBackground.Dark/v1/all");
    let text = std::fs::read_to_string(background).unwrap();
    assert!(text.contains("dream-os-dark.png"));
}

#[test]
fn shortcuts_install_preserves_user_entries() {
    let home = tempfile::tempdir().unwrap();
    let dir = home
        .path()
        .join(".config/cosmic/com.system76.CosmicSettings.Shortcuts/v1");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("custom"),
        "{\n    (modifiers: [Super], key: \"k\"): Spawn(\"keep\"),\n}\n",
    )
    .unwrap();

    let output = run(home.path(), &["install", "shortcuts"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = std::fs::read_to_string(dir.join("custom")).unwrap();
    assert!(text.contains("keep"));
    assert!(text.contains(">>> dream-os-managed"));
    assert!(ron::from_str::<ron::Value>(&text).is_ok());
}

#[test]
fn session_dry_run_writes_nothing() {
    let home = tempfile::tempdir().unwrap();
    let output = run(home.path(), &["--dry-run", "install", "session"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!home.path().join(".config/systemd/user").exists());
}

#[test]
fn appearance_dry_run_does_not_touch_the_home() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(
        home.path()
            .join(".config/cosmic/com.system76.CosmicPanel.Panel/v1"),
    )
    .unwrap();
    std::fs::create_dir_all(
        home.path()
            .join(".config/cosmic/com.system76.CosmicPanel.Dock/v1"),
    )
    .unwrap();
    let output = run(home.path(), &["--dry-run", "appearance", "apply"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        !home
            .path()
            .join(".config/cosmic/com.system76.CosmicPanel.Panel/v1/plugins_wings")
            .exists()
    );
}

#[test]
fn install_all_dry_run_writes_nothing() {
    let home = tempfile::tempdir().unwrap();
    let output = run(home.path(), &["--dry-run", "install", "all"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!home.path().join(".config").exists());
    assert!(!home.path().join(".local").exists());
}

#[test]
fn services_dry_run_writes_nothing() {
    let home = tempfile::tempdir().unwrap();
    let output = run(home.path(), &["--dry-run", "services", "install"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!home.path().join(".config/systemd/user").exists());
}

#[test]
fn active_window_dry_run_does_not_clone() {
    let home = tempfile::tempdir().unwrap();
    let output = run(home.path(), &["--dry-run", "install", "active-window"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!home.path().join(".cache/dream-os").exists());
}

#[test]
fn sync_and_gtk_radius_do_not_require_a_repo() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    for command in [
        vec![
            "--home",
            home.path().to_str().unwrap(),
            "--dry-run",
            "appearance",
            "sync",
        ],
        vec![
            "--home",
            home.path().to_str().unwrap(),
            "--dry-run",
            "gtk-radius",
            "apply",
        ],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_dream"))
            .args(command)
            .current_dir(cwd.path())
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn doctor_is_read_only() {
    let home = tempfile::tempdir().unwrap();
    let output = run(home.path(), &["doctor"]);
    let text = stdout(&output);
    assert!(text.contains("COSMIC"));
    assert!(!home.path().join(".config").exists());
}

#[test]
fn patches_status_reports_the_registry() {
    let home = tempfile::tempdir().unwrap();
    let output = run(home.path(), &["patches", "status"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("panel-invisible-handle"));
}
