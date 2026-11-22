//! Small, pure helpers shared across modules.

pub mod bytes;
#[cfg(any(windows, test))]
pub mod drive_letter;
pub mod path;
#[cfg(any(windows, test))]
pub mod powershell;
pub mod serde_uuid;
pub mod text;
pub mod utf16;
