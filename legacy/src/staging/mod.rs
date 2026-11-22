//! Where the live payload is staged: the ESP when it has room, otherwise a temporary FAT32
//! partition carved from the end of the freed region.

mod plan;

pub use plan::{Location, StagingPlan, partition_size};

use crate::util::bytes::{GIB, MIB};

/// Filesystem label of a dedicated staging partition. It is found by PARTUUID, never by label.
pub const STAGING_LABEL: &str = "CROWNSTAGE";

/// Room left on the medium above the payload for FAT32 cluster rounding.
pub const STAGING_SLACK_BYTES: u64 = 256 * MIB;

pub const MIN_STAGING_BYTES: u64 = GIB;

pub const FAT32_MAX_FILE_BYTES: u64 = 4 * GIB - 1;
