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

pub struct Windows;
