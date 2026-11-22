//! Everything that touches the running operating system, behind one trait with a Windows and
//! a Linux backend. Callers use [`Host`], which is whichever backend this build targets.
//!
//! Each backend's pure parsing (`wire`) also compiles under `cfg(test)` on every host, so the
//! wire formats of both are tested wherever `cargo test` runs.

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(any(windows, test))]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::{DiskId, Linux as Host};
#[cfg(windows)]
pub use windows::{DiskId, Windows as Host};

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("Migration Assistant runs on Windows and Linux hosts only");

use std::borrow::Cow;
use std::path::Path;

use anyhow::Result;
use efivar::VarManager;

use crate::disk::{Disk, HostDisk, Partition, ShrinkPlan, SupportedSize};
use crate::preflight::Facts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostOs {
    #[cfg_attr(not(windows), allow(dead_code))]
    Windows,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Linux,
}

/// A mounted filesystem the payload is written to. Dropping it detaches it best-effort;
/// [`Volume::release`] reports failure.
pub trait Volume {
    fn root(&self) -> &Path;
    fn release(self) -> Result<()>;
}

pub trait Platform {
    type Volume: Volume;

    /// The running system's display name, e.g. `Windows` or `Fedora Linux`.
    fn os_name() -> Cow<'static, str>;
    fn require_elevation() -> Result<()>;
    /// Elevation can strip the desktop session; this reconnects to the invoking user's.
    /// Must run before any other thread starts.
    fn adopt_invoking_desktop() {}
    fn enable_firmware_access() -> Result<()>;
    fn open_firmware() -> Result<Box<dyn VarManager>>;

    fn locate_host() -> Result<HostDisk>;
    fn partitions(disk: &Disk) -> Result<Vec<Partition>>;
    fn supported_size(disk: &Disk, host: &Partition) -> Result<SupportedSize>;
    fn facts(disk: &Disk, host: &Partition) -> Result<Facts>;
    fn free_space(path: &Path) -> Result<u64>;

    /// Shrinks the system filesystem and partition to `plan.new_size`; callers re-read the
    /// table to verify.
    fn shrink(disk: &Disk, host: &Partition, plan: &ShrinkPlan) -> Result<()>;
    fn mount_esp(esp: &Partition) -> Result<Self::Volume>;
    /// Creates, formats (FAT32) and mounts a staging partition at exactly `offset`/`size`.
    fn create_staging(disk: &Disk, offset: u64, size: u64) -> Result<(Partition, Self::Volume)>;
    fn delete_partition(disk: &DiskId, number: u32) -> Result<()>;

    /// Asks for a normal restart; applications are not force-closed.
    fn restart() -> Result<()>;

    fn report_fatal(message: &str) {
        eprintln!("{}: {message}", crate::APP_NAME);
    }
}
