//! Running a helper program with the C locale and turning failure into a readable error.

use std::io::Write as _;
use std::process::{Command, Output, Stdio};

use anyhow::{Context as _, Result, bail};

use migration_util::text::truncate;

const MAX_ERROR_CHARS: usize = 300;
const TOOL_PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";

pub fn required(name: &str) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if std::env::split_paths(TOOL_PATH).any(|path| {
        path.join(name)
            .metadata()
            .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
    }) {
        Ok(())
    } else {
        bail!("Install the required system tool {name} before staging.")
    }
}

pub fn run(command: &mut Command) -> Result<String> {
    checked(command, None)
}

pub fn run_with_input(command: &mut Command, input: &str) -> Result<String> {
    checked(command, Some(input))
}

/// Stdout when the program succeeds, `None` when it exits non-zero (e.g. "not found").
pub fn run_if_success(command: &mut Command) -> Result<Option<String>> {
    let output = spawn(command, None)?;
    Ok(output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned()))
}

fn checked(command: &mut Command, input: Option<&str>) -> Result<String> {
    let output = spawn(command, input)?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let reason = stderr
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("no error output");
        bail!(
            "{} failed ({}): {}",
            command.get_program().to_string_lossy(),
            output.status,
            truncate(reason, MAX_ERROR_CHARS)
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn spawn(command: &mut Command, input: Option<&str>) -> Result<Output> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .env("PATH", TOOL_PATH)
        .env("LC_ALL", "C")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("could not run {program}; is it installed?"))?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin
            .write_all(input.as_bytes())
            .with_context(|| format!("could not write to {program}"))?;
    }
    child
        .wait_with_output()
        .with_context(|| format!("{program} did not finish"))
}
