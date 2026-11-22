//! Where the live payload is staged: the ESP when it has room, otherwise a temporary FAT32
//! partition carved from the end of the freed region.

mod plan;

pub use plan::{Location, StagingPlan, partition_size};

use migration_util::bytes::GIB;

/// Filesystem label of a dedicated staging partition. It is found by PARTUUID, never by label.
pub const STAGING_LABEL: &str = "CROWNSTAGE";

pub const MIN_STAGING_BYTES: u64 = GIB;
