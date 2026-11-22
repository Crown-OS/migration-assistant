//! Running a generated PowerShell script and parsing its JSON answer. Every disk operation
//! goes through here, so Windows itself does the NTFS work.

use anyhow::{Context as _, Result, ensure};
use serde::de::DeserializeOwned;

use crate::command::hidden;
use migration_util::powershell::{encode_script, first_useful_line};
use migration_util::text::truncate;

const MAX_ECHOED_CHARS: usize = 300;

/// Fails on a non-zero exit or on anything written to the error stream.
pub fn run(script: &str) -> Result<String> {
    let output = hidden("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
        ])
        .arg(encode_script(script))
        .output()
        .context("could not start powershell.exe, which the disk operations require")?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    ensure!(
        output.status.success() && stderr.trim().is_empty(),
        "PowerShell reported an error: {}",
        first_useful_line(&stderr).unwrap_or("no error output")
    );
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub fn run_json<T: DeserializeOwned>(script: &str) -> Result<T> {
    let stdout = run(script)?;
    serde_json::from_str(&stdout).with_context(|| {
        format!(
            "could not understand PowerShell's answer: {}",
            truncate(&stdout, MAX_ECHOED_CHARS)
        )
    })
}
