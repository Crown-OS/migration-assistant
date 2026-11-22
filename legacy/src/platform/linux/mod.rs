//! Linux backend: util-linux (`lsblk`, `sfdisk`, `partx`, `findmnt`), `btrfs-progs`,
//! `mkfs.fat`, efivarfs and direct `mount(2)`.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

#[cfg(target_os = "linux")]
mod command;
#[cfg(target_os = "linux")]
mod host;
#[cfg(target_os = "linux")]
mod mount;
#[cfg(target_os = "linux")]
mod session;
mod wire;

use std::fmt;
use std::path::PathBuf;

/// The whole-disk block device, e.g. `/dev/nvme0n1`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiskId(pub PathBuf);

impl DiskId {
    /// Linux has no disk numbers; the handoff field is diagnostic only.
    pub const fn diagnostic_number(&self) -> u32 {
        0
    }
}

impl fmt::Display for DiskId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.display().fmt(formatter)
    }
}

pub struct Linux;
