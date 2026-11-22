//! Migration Assistant: stages the CrownOS live installer from a running Windows or
//! Linux system and hands off to it through a one-shot UEFI boot entry.
//!
//! See `CLAUDE.md` for the architecture.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod disk;
mod nvram;
mod oobe;
mod payload;
mod platform;
mod preflight;
mod staging;
mod ui;
mod util;

use std::process::ExitCode;

use anyhow::{Context as _, Result};

use platform::{Host, Platform};

pub const APP_NAME: &str = "Migration Assistant";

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
    ui::run().context("the window could not be opened")
}
