use std::fmt;
use std::path::PathBuf;

/// Identifies the whole disk: Windows' Storage disk number or Linux's block device path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskId {
    Number(u32),
    DevicePath(PathBuf),
}

impl DiskId {
    /// Linux has no disk numbers; the handoff field is diagnostic only.
    pub const fn diagnostic_number(&self) -> u32 {
        match self {
            Self::Number(number) => *number,
            Self::DevicePath(_) => 0,
        }
    }
}

impl fmt::Display for DiskId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => number.fmt(formatter),
            Self::DevicePath(path) => path.display().fmt(formatter),
        }
    }
}
