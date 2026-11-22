//! Spawning console tools from a GUI process without flashing a console window.

use std::os::windows::process::CommandExt as _;
use std::process::Command;

use anyhow::{Context as _, Result, bail};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn hidden(program: &str) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// Runs to completion; tools like `mountvol` report errors on either stream.
pub fn run(command: &mut Command) -> Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let output = command
        .output()
        .with_context(|| format!("could not run {program}"))?;
    if output.status.success() {
        return Ok(());
    }
    let text = [&output.stderr, &output.stdout]
        .into_iter()
        .map(|bytes| String::from_utf8_lossy(bytes).trim().to_owned())
        .find(|text| !text.is_empty())
        .unwrap_or_default();
    bail!(
        "{program} failed ({}): {}",
        output.status,
        text.lines().next().unwrap_or("no output")
    )
}
