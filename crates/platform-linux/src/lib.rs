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

pub struct Linux;
