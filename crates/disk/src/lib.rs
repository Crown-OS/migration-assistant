//! The disk model shared by every platform backend, and the shrink arithmetic.

mod disk_id;
pub mod model;
mod shrink;

pub use disk_id::DiskId;
pub use model::{Disk, HostDisk, Partition, PartitionTable, SupportedSize, fixtures, gap_after};
pub use shrink::{HOST_HEADROOM_BYTES, MIN_LINUX_BYTES, ShrinkError, ShrinkPlan};
