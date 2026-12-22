use std::collections::BTreeMap;
use std::path::PathBuf;

/// Result of running a system command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    pub fn success(stdout: impl Into<String>) -> Self {
        Self {
            status: 0,
            stdout: stdout.into(),
            stderr: String::new(),
        }
    }

    pub fn failure(status: i32, stderr: impl Into<String>) -> Self {
        Self {
            status,
            stdout: String::new(),
            stderr: stderr.into(),
        }
    }

    pub fn ok(&self) -> bool {
        self.status == 0
    }
}

/// Abstraction so every mutating path can be verified with a fake runner.
pub trait Runner {
    fn run(&self, program: &str, args: &[&str]) -> std::io::Result<Output>;
    fn which(&self, program: &str) -> Option<PathBuf>;
    /// Run a command with a specific working directory. Toolchain-aware tools
    /// such as `cargo` select their toolchain from the working directory, so
    /// builds must not inherit the caller's directory.
    fn run_in(
        &self,
        _dir: &std::path::Path,
        program: &str,
        args: &[&str],
    ) -> std::io::Result<Output> {
        self.run(program, args)
    }
}

#[derive(Clone, Debug, Default)]
pub struct SystemRunner {
    env: Vec<(String, String)>,
}

impl SystemRunner {
    pub fn with_env(env: Vec<(String, String)>) -> Self {
        Self { env }
    }

    fn run_command(
        &self,
        dir: Option<&std::path::Path>,
        program: &str,
        args: &[&str],
    ) -> std::io::Result<Output> {
        let mut command = std::process::Command::new(program);
        command.args(args);
        if let Some(dir) = dir {
            command.current_dir(dir);
        }
        for (key, value) in &self.env {
            command.env(key, value);
        }
        let output = command.output()?;
        Ok(Output {
            status: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

impl Runner for SystemRunner {
    fn run(&self, program: &str, args: &[&str]) -> std::io::Result<Output> {
        self.run_command(None, program, args)
    }

    fn run_in(
        &self,
        dir: &std::path::Path,
        program: &str,
        args: &[&str],
    ) -> std::io::Result<Output> {
        self.run_command(Some(dir), program, args)
    }

    fn which(&self, program: &str) -> Option<PathBuf> {
        let path = std::env::var_os("PATH")?;
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join(program);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }
}

/// Deterministic runner used by tests and `--dry-run` planners.
#[derive(Clone, Debug, Default)]
pub struct FakeRunner {
    responses: BTreeMap<String, Output>,
    binaries: BTreeMap<String, PathBuf>,
}

impl FakeRunner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, program: &str, args: &[&str], output: Output) -> Self {
        self.responses.insert(key(program, args), output);
        self
    }

    pub fn with_binary(mut self, program: &str, path: impl Into<PathBuf>) -> Self {
        self.binaries.insert(program.to_string(), path.into());
        self
    }

    pub fn set(&mut self, program: &str, args: &[&str], output: Output) {
        self.responses.insert(key(program, args), output);
    }
}

fn key(program: &str, args: &[&str]) -> String {
    let mut key = program.to_string();
    for arg in args {
        key.push('\u{1f}');
        key.push_str(arg);
    }
    key
}

impl Runner for FakeRunner {
    fn run(&self, program: &str, args: &[&str]) -> std::io::Result<Output> {
        match self.responses.get(&key(program, args)) {
            Some(output) => Ok(output.clone()),
            None => Ok(Output::failure(
                127,
                format!("fake runner: no response for {program} {args:?}"),
            )),
        }
    }

    fn which(&self, program: &str) -> Option<PathBuf> {
        self.binaries.get(program).cloned()
    }
}

pub fn run_checked(runner: &dyn Runner, program: &str, args: &[&str]) -> anyhow::Result<Output> {
    run_checked_in(runner, None, program, args)
}

pub fn run_checked_in(
    runner: &dyn Runner,
    dir: Option<&std::path::Path>,
    program: &str,
    args: &[&str],
) -> anyhow::Result<Output> {
    let output = match dir {
        Some(dir) => runner.run_in(dir, program, args)?,
        None => runner.run(program, args)?,
    };
    if !output.ok() {
        anyhow::bail!(
            "{program} exited with {}: {}",
            output.status,
            output.stderr.trim()
        );
    }
    Ok(output)
}

pub fn run_optional(runner: &dyn Runner, program: &str, args: &[&str]) -> Option<Output> {
    runner.run(program, args).ok().filter(Output::ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_runner_is_deterministic() {
        let runner = FakeRunner::new().with(
            "dpkg-query",
            &["-W", "-f=${Version}", "cosmic-panel"],
            Output::success("1.12.0~123~26.04~deadbee\n"),
        );
        assert!(
            runner
                .run("dpkg-query", &["-W", "-f=${Version}", "cosmic-panel"])
                .unwrap()
                .ok()
        );
        assert!(!runner.run("dpkg-query", &["nope"]).unwrap().ok());
    }

    #[test]
    fn run_checked_reports_failure() {
        let runner = FakeRunner::new().with("false", &[], Output::failure(1, "nope"));
        assert!(run_checked(&runner, "false", &[]).is_err());
    }
}
