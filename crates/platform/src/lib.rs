//! Everything that touches the running operating system, behind one trait implemented by a
//! Windows and a Linux backend crate.
//!
//! Each backend crate (`migration-platform-windows`, `migration-platform-linux`) has a pure
//! `wire` module that compiles on every host, so both wire formats are tested wherever
//! `cargo test` runs.

use std::borrow::Cow;
use std::path::Path;

use anyhow::Result;
use efivar::VarManager;
use migration_disk::{Disk, HostDisk, Partition, ShrinkPlan, SupportedSize};
use migration_preflight::Facts;

pub use migration_preflight::HostOs;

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
    fn journal_path() -> Result<std::path::PathBuf>;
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
    fn check_helpers(resize: bool, dedicated: bool) -> Result<()>;

    /// Shrinks the system filesystem and partition to `plan.new_size`; callers re-read the
    /// table to verify.
    fn shrink(disk: &Disk, host: &Partition, plan: &ShrinkPlan) -> Result<()>;
    fn mount_esp(esp: &Partition) -> Result<Self::Volume>;
    /// Mounts a CrownOS `.iso` read-only so the payload can be read from it.
    fn mount_image(image: &Path) -> Result<Self::Volume>;
    /// Creates, formats (FAT32) and mounts a staging partition at exactly `offset`/`size`.
    fn create_staging(disk: &Disk, offset: u64, size: u64) -> Result<(Partition, Self::Volume)>;
    fn delete_partition(disk: &Disk, partition: &Partition) -> Result<()>;

    /// Asks for a normal restart; applications are not force-closed.
    fn restart() -> Result<()>;

    fn report_fatal(message: &str) {
        eprintln!("{}: {message}", migration_util::APP_NAME);
    }
}
