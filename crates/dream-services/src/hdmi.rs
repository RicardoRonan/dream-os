use anyhow::{Context, Result};
use dream_core::process::{Runner, run_optional};

pub const DEFAULT_OUTPUT: &str = "HDMI-A-3";

pub fn connector_connected(output: &str) -> bool {
    let Ok(entries) = std::fs::read_dir("/sys/class/drm") else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(&format!("-{output}")) {
            continue;
        }
        if std::fs::read_to_string(entry.path().join("status"))
            .map(|status| status.trim() == "connected")
            .unwrap_or(false)
        {
            return true;
        }
    }
    false
}

pub fn fix(runner: &dyn Runner, output: &str) -> bool {
    if !connector_connected(output) {
        tracing::info!("skip: {output} not connected");
        return false;
    }
    let Some(list) = run_optional(runner, "cosmic-randr", &["list"]) else {
        tracing::warn!("cosmic-randr unavailable");
        return false;
    };
    let _ = list;
    let disabled = run_optional(runner, "cosmic-randr", &["disable", output]).is_some();
    std::thread::sleep(std::time::Duration::from_secs(1));
    let enabled = run_optional(runner, "cosmic-randr", &["enable", output]).is_some();
    disabled && enabled
}

pub fn watch(runner: &dyn Runner, output: String) -> Result<()> {
    let connection = zbus::blocking::Connection::system().context("connecting to system bus")?;
    let proxy: zbus::blocking::Proxy<'_> = zbus::blocking::Proxy::new(
        &connection,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )?;
    let signals = proxy.receive_signal("PrepareForSleep")?;
    for message in signals {
        let sleeping = message
            .body()
            .deserialize::<(bool,)>()
            .map(|(sleeping,)| sleeping)
            .unwrap_or(true);
        if !sleeping {
            tracing::info!("resuming; cycling {output}");
            fix(runner, &output);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dream_core::process::FakeRunner;

    #[test]
    fn missing_connector_is_a_safe_no_op() {
        let runner = FakeRunner::new();
        assert!(!fix(&runner, "this-output-does-not-exist"));
    }
}
