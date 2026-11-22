//! The one-shot UEFI handoff: a `Boot####` load option for the staged kernel, then
//! `BootNext`. `BootOrder` is never touched, so a failed install leaves nothing permanent.

mod cmdline;
mod entry;

pub use cmdline::KernelCmdline;
pub use entry::install;

use anyhow::Result;
use efivar::VarManager;

use crate::platform::{Host, Platform};

pub fn open() -> Result<Box<dyn VarManager>> {
    Host::open_firmware()
}
