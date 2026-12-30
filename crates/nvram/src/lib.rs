//! The one-shot UEFI handoff: a `Boot####` load option for the staged kernel, then
//! `BootNext`. `BootOrder` is never changed.

mod cmdline;
mod entry;

pub use cmdline::{BootTarget, KernelCmdline};
pub use entry::{ensure_available, install};

use anyhow::Result;
use efivar::VarManager;
use migration_platform::Platform;

pub fn open<P: Platform>() -> Result<Box<dyn VarManager>> {
    P::open_firmware()
}
