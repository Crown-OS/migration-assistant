//! Spawning console tools from a GUI process without flashing a console window.

use std::os::windows::process::CommandExt as _;
use std::process::Command;

use anyhow::{Context as _, Result, bail, ensure};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn hidden(program: &str) -> Result<Command> {
    let mut path = [0u16; 260];
    // SAFETY: Windows receives the length of the writable UTF-16 buffer.
    let length = unsafe { GetSystemDirectoryW(Some(&mut path)) } as usize;
    ensure!(
        (1..path.len()).contains(&length),
        "Cannot locate the Windows system tools."
    );
    let root = std::path::PathBuf::from(String::from_utf16(&path[..length])?);
    let mut command = Command::new(root.join(program));
    command.creation_flags(CREATE_NO_WINDOW);
    Ok(command)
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
