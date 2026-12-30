//! The live environment: which files it is made of, where they come from, where they go.

mod copy;
mod file;
mod size;
mod source;
mod verified;

pub use copy::{stage, write_oobe};
pub use file::{BASE_DIR, OOBE_PATH, PayloadFile};
pub use size::{FAT32_MAX_FILE_BYTES, PayloadSize, STAGING_SLACK_BYTES};
pub use source::Source;

pub mod fixtures {
    pub use super::size::fixtures::*;
    #[cfg(test)]
    pub use super::source::fixtures::*;
}
