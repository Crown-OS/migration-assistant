//! The disk model shared by every platform backend, and the shrink arithmetic.

mod model;
mod shrink;

pub use model::{Disk, HostDisk, Partition, PartitionTable, SupportedSize, gap_after};
pub use shrink::{MIN_LINUX_BYTES, ShrinkPlan};

#[cfg(test)]
pub use model::fixtures;
