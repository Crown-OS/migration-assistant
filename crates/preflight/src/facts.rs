//! Machine facts gathered by the platform backend, judged by [`super::evaluate`].

use std::borrow::Cow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostOs {
    Windows,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Firmware {
    Uefi,
    Bios,
    /// Treated as a blocker: the design must know it is on UEFI.
    #[cfg_attr(not(windows), allow(dead_code))]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecureBoot {
    Enabled,
    Disabled,
    Unsupported,
    Unknown,
}

/// Full-disk encryption of the system volume: BitLocker on Windows, LUKS on Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encryption {
    None,
    /// Supported by the system but not protecting the volume (suspended or never enabled).
    #[cfg_attr(not(windows), allow(dead_code))]
    Available,
    Active,
    Unknown,
}

/// Whether the running system can shrink its own filesystem while mounted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShrinkSupport {
    Online,
    /// Names what the system is installed on, e.g. `"ext4"`.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Unsupported(Cow<'static, str>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub host: HostOs,
    pub firmware: Firmware,
    pub secure_boot: SecureBoot,
    pub encryption: Encryption,
    pub shrink_support: ShrinkSupport,
    /// A missing reading is zero and blocks staging.
    pub total_ram_bytes: u64,
}

impl Facts {
    pub fn healthy(host: HostOs) -> Self {
        Self {
            host,
            firmware: Firmware::Uefi,
            secure_boot: SecureBoot::Disabled,
            encryption: Encryption::None,
            shrink_support: ShrinkSupport::Online,
            total_ram_bytes: 16 * migration_util::bytes::GIB,
        }
    }
}
