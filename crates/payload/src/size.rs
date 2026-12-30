//! Payload sizes and the FAT32 constraints they must satisfy.

use super::PayloadFile;
use migration_util::bytes::MIB;

/// Room left on the medium above the payload for FAT32 cluster rounding.
pub const STAGING_SLACK_BYTES: u64 = 256 * MIB;

pub use install_preflight::FAT32_MAX_FILE_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PayloadSize {
    pub kernel: u64,
    pub initramfs: u64,
    pub root_image: u64,
}

impl PayloadSize {
    pub const fn of(&self, file: PayloadFile) -> u64 {
        match file {
            PayloadFile::Kernel | PayloadFile::ArmKernel => self.kernel,
            PayloadFile::Initramfs => self.initramfs,
            PayloadFile::RootImage | PayloadFile::ArmRootImage => self.root_image,
        }
    }

    pub fn total(&self) -> u64 {
        PayloadFile::ALL
            .into_iter()
            .map(|file| self.of(file))
            .fold(0, u64::saturating_add)
    }

    /// What a staging medium must have free, cluster rounding included.
    pub fn required(&self) -> u64 {
        self.total().saturating_add(STAGING_SLACK_BYTES)
    }

    pub fn too_big_for_fat32(&self) -> Option<(PayloadFile, u64)> {
        PayloadFile::ALL
            .into_iter()
            .map(|file| (file, self.of(file)))
            .find(|(_, size)| *size > FAT32_MAX_FILE_BYTES)
    }
}

pub mod fixtures {
    use super::PayloadSize;
    use migration_util::bytes::MIB;

    pub const fn archiso() -> PayloadSize {
        PayloadSize {
            kernel: 15 * MIB,
            initramfs: 110 * MIB,
            root_image: 1000 * MIB,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::archiso;
    use super::*;
    use migration_util::bytes::{GIB, MIB};

    #[test]
    fn a_payload_knows_its_own_size() {
        assert_eq!(archiso().total(), 1125 * MIB);
        assert_eq!(archiso().required(), 1125 * MIB + STAGING_SLACK_BYTES);
    }

    #[test]
    fn a_file_over_the_fat32_limit_is_named() {
        let oversized = PayloadSize {
            root_image: 5 * GIB,
            ..archiso()
        };
        assert_eq!(
            oversized.too_big_for_fat32(),
            Some((PayloadFile::RootImage, 5 * GIB))
        );
        let boundary = PayloadSize {
            root_image: FAT32_MAX_FILE_BYTES,
            ..archiso()
        };
        assert_eq!(boundary.too_big_for_fat32(), None);
    }
}
