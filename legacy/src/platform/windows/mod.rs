//! Windows backend: the Storage cmdlets through PowerShell, `mountvol`, and Win32 for token
//! privileges, firmware type and free space.

#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod command;
#[cfg(windows)]
mod host;
#[cfg(windows)]
mod powershell;
#[cfg(windows)]
mod privilege;
#[cfg(windows)]
mod volume;
mod wire;

use std::fmt;

/// The Storage stack's disk number, e.g. `0`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiskId(pub u32);

impl DiskId {
    pub const fn diagnostic_number(&self) -> u32 {
        self.0
    }
}

impl fmt::Display for DiskId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

pub struct Windows;
