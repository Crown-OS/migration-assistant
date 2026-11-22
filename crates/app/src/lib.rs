//! The install: survey the machine, build a validated [`Plan`], execute it.
//!
//! Steps are ordered by how bad it is to stop after them, and the NVRAM write is last: until
//! then the machine still boots exactly as before. Rollback deletes the staging partition but
//! never grows the system partition back — a second resize risks the filesystem to reclaim
//! space that costs nothing to leave unallocated.

mod execute;
mod machine;
mod plan;
mod progress;
mod rollback;

pub use execute::execute;
pub use machine::{ALLOCATION_STEP_BYTES, DiskRegion, Machine, Preset, survey};
pub use plan::Plan;
pub use progress::{Stage, Success, Update};

#[doc(hidden)]
pub use machine::fixtures;
