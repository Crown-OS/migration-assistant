//! Everything that must be true before the disk is touched. Every blocker is discovered and
//! reported together, before any mutation.

mod evaluate;
mod facts;
mod report;

pub use evaluate::{evaluate, evaluate_with_space};
pub use facts::{Encryption, Facts, Firmware, HostOs, SecureBoot, ShrinkSupport};
pub use report::{Finding, Report, Severity};

use migration_util::bytes::MIB;

/// `copytoram=y` holds the whole squashfs in RAM alongside the running installer.
pub use install_preflight::MIN_RAM_BYTES;

/// Below this the shared ESP may not fit more than one or two Linux kernels.
pub const ROOMY_ESP_BYTES: u64 = 300 * MIB;
