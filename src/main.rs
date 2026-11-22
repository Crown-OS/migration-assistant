//! Migration Assistant: stages the CrownOS live installer from a running Windows or
//! Linux system and hands off to it through a one-shot UEFI boot entry.
//!
//! See `CLAUDE.md` for the architecture.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context as _, Result};
use migration_platform::Platform;

#[cfg(target_os = "linux")]
type Host = migration_platform_linux::Linux;
#[cfg(windows)]
type Host = migration_platform_windows::Windows;
#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("Migration Assistant runs on Windows and Linux hosts only");

fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            Host::report_fatal(&format!("{error:#}"));
            ExitCode::FAILURE
        }
    }
}

fn start() -> Result<()> {
    Host::require_elevation()?;
    Host::adopt_invoking_desktop();
    Host::enable_firmware_access()?;
    let payload = std::env::args_os().nth(1).map(PathBuf::from);
    migration_ui::run::<Host>(payload.as_deref()).context("the window could not be opened")
}
