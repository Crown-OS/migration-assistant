//! Undoing a failed run. Only the staging partition is ever removed: the boot entry cleans up
//! after itself inside [`migration_nvram::install`], and the shrink is never reversed.

use migration_disk::DiskId;
use migration_platform::Platform;

#[derive(Debug, Default)]
pub struct Rollback {
    staging_partition: Option<(DiskId, u32)>,
}

impl Rollback {
    pub fn staging_partition_created(&mut self, disk: DiskId, number: u32) {
        self.staging_partition = Some((disk, number));
    }

    /// Best effort; returns what was (or could not be) undone, for the failure screen.
    pub fn run<P: Platform>(self) -> Vec<String> {
        self.staging_partition
            .into_iter()
            .map(|(disk, number)| match P::delete_partition(&disk, number) {
                Ok(()) => format!("removed the temporary partition {number}"),
                Err(error) => {
                    format!("could not remove the temporary partition {number} ({error:#})")
                }
            })
            .collect()
    }
}
