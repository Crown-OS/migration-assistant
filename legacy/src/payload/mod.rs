//! The live environment: which files it is made of, where they come from, where they go.

mod copy;
mod file;
mod size;
mod source;

pub use copy::{stage, write_oobe};
pub use file::{BASE_DIR, OOBE_PATH, PayloadFile};
pub use size::PayloadSize;
pub use source::Source;

#[cfg(test)]
pub mod fixtures {
    pub use super::size::fixtures::*;
    pub use super::source::fixtures::*;
}
