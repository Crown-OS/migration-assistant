//! The pure ESP-versus-partition decision.

use thiserror::Error;

use crate::MIN_STAGING_BYTES;
use migration_oobe::StagingKind;
use migration_payload::{PayloadFile, PayloadSize};
use migration_util::bytes::{align_down, align_up, format_bytes};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    Esp,
    Partition { offset: u64, size: u64 },
}

impl Location {
    pub const fn kind(self) -> StagingKind {
        match self {
            Self::Esp => StagingKind::Esp,
            Self::Partition { .. } => StagingKind::Partition,
        }
    }

    /// Only a partition this program created may be deleted after the install.
    pub const fn is_reclaimable(self) -> bool {
        matches!(self, Self::Partition { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StagingPlan {
    pub location: Location,
    /// The part of the freed region left for the CrownOS root partition.
    pub room_for_root: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StagingError {
    #[error(
        "{} is {}, more than the 4 GB a FAT32 partition can hold in one file. The installer \
         payload has to be rebuilt smaller.",
        .file.name(), format_bytes(*.size)
    )]
    FileTooLargeForFat32 { file: PayloadFile, size: u64 },
    #[error(
        "The installer needs {} to stage from. This PC's EFI partition has {} free and only {} \
         was freed for CrownOS, so neither can hold it. Allocating more space to CrownOS will \
         fix this.",
        format_bytes(*.needed), format_bytes(*.esp_free), format_bytes(*.freed_region)
    )]
    NotEnoughRoom {
        needed: u64,
        esp_free: u64,
        freed_region: u64,
    },
    #[error(
        "Staging the installer needs {} of the space allocated to CrownOS, which would leave \
         only {} for CrownOS itself — less than the {} it needs. Allocate more space to CrownOS.",
        format_bytes(*.staging), format_bytes(*.left_for_root), format_bytes(*.root_minimum)
    )]
    WouldStarveRoot {
        staging: u64,
        left_for_root: u64,
        root_minimum: u64,
    },
}

impl StagingPlan {
    pub fn decide(
        payload: PayloadSize,
        esp_free: u64,
        free_start: u64,
        freed_bytes: u64,
        root_minimum: u64,
    ) -> Result<Self, StagingError> {
        if let Some((file, size)) = payload.too_big_for_fat32() {
            return Err(StagingError::FileTooLargeForFat32 { file, size });
        }

        let needed = payload.required();
        if esp_free >= needed {
            return Ok(Self {
                location: Location::Esp,
                room_for_root: freed_bytes,
            });
        }

        let size = partition_size(payload);
        if size > freed_bytes {
            return Err(StagingError::NotEnoughRoom {
                needed,
                esp_free,
                freed_region: freed_bytes,
            });
        }
        let offset = align_down(free_start.saturating_add(freed_bytes - size));
        let room_for_root = offset.saturating_sub(free_start);
        if room_for_root < root_minimum {
            return Err(StagingError::WouldStarveRoot {
                staging: size,
                left_for_root: room_for_root,
                root_minimum,
            });
        }

        Ok(Self {
            location: Location::Partition { offset, size },
            room_for_root,
        })
    }

    pub const fn consumes_from_freed_region(&self) -> u64 {
        match self.location {
            Location::Esp => 0,
            Location::Partition { size, .. } => size,
        }
    }
}

/// The size of a dedicated staging partition for `payload`.
pub fn partition_size(payload: PayloadSize) -> u64 {
    align_up(payload.required().max(MIN_STAGING_BYTES))
}

#[cfg(test)]
mod tests {
    use super::*;
    use migration_payload::fixtures::archiso;
    use migration_util::bytes::{ALIGNMENT_BYTES, GIB, MIB};

    const ROOT_MIN: u64 = 24 * GIB;

    #[test]
    fn a_file_too_big_for_fat32_rules_out_every_medium() {
        let oversized = PayloadSize {
            root_image: 5 * GIB,
            ..archiso()
        };
        assert_eq!(
            StagingPlan::decide(oversized, 100 * GIB, 400 * GIB, 500 * GIB, ROOT_MIN),
            Err(StagingError::FileTooLargeForFat32 {
                file: PayloadFile::RootImage,
                size: 5 * GIB
            })
        );
    }

    #[test]
    fn a_roomy_esp_is_used_and_leaves_the_whole_region_for_root() {
        let plan = StagingPlan::decide(archiso(), 2 * GIB, 400 * GIB, 100 * GIB, ROOT_MIN)
            .expect("fits on the ESP");
        assert_eq!(plan.location, Location::Esp);
        assert_eq!(plan.room_for_root, 100 * GIB);
        assert_eq!(plan.consumes_from_freed_region(), 0);
        assert!(!plan.location.is_reclaimable());
        assert_eq!(plan.location.kind(), StagingKind::Esp);
    }

    #[test]
    fn a_stock_esp_falls_back_to_an_aligned_partition_at_the_end_of_the_region() {
        let plan = StagingPlan::decide(archiso(), 60 * MIB, 400 * GIB, 100 * GIB, ROOT_MIN)
            .expect("falls back");
        let Location::Partition { offset, size } = plan.location else {
            panic!("expected a partition, got {:?}", plan.location);
        };
        assert!(size >= archiso().required());
        assert_eq!(size % ALIGNMENT_BYTES, 0);
        assert_eq!(offset % ALIGNMENT_BYTES, 0);
        assert_eq!(offset + size, 500 * GIB);
        assert_eq!(plan.room_for_root, 100 * GIB - size);
        assert!(plan.location.is_reclaimable());
    }

    #[test]
    fn an_esp_with_exactly_enough_room_is_used() {
        let needed = archiso().required();
        let exact = StagingPlan::decide(archiso(), needed, 400 * GIB, 100 * GIB, ROOT_MIN);
        assert_eq!(exact.map(|plan| plan.location), Ok(Location::Esp));
        let short = StagingPlan::decide(archiso(), needed - 1, 400 * GIB, 100 * GIB, ROOT_MIN);
        assert!(matches!(
            short.map(|plan| plan.location),
            Ok(Location::Partition { .. })
        ));
    }

    #[test]
    fn a_tiny_allocation_with_a_small_esp_is_refused() {
        let error = StagingPlan::decide(archiso(), 60 * MIB, 400 * GIB, 512 * MIB, ROOT_MIN)
            .expect_err("does not fit");
        assert!(matches!(error, StagingError::NotEnoughRoom { .. }));
        assert!(error.to_string().contains("Allocating more space"));
    }

    #[test]
    fn staging_must_not_starve_the_root_partition() {
        let error = StagingPlan::decide(archiso(), 60 * MIB, 400 * GIB, 25 * GIB, ROOT_MIN)
            .expect_err("starves root");
        let StagingError::WouldStarveRoot {
            staging,
            left_for_root,
            root_minimum,
        } = error
        else {
            panic!("expected WouldStarveRoot, got {error:?}");
        };
        assert_eq!(root_minimum, ROOT_MIN);
        assert_eq!(staging + left_for_root, 25 * GIB);

        let plan = StagingPlan::decide(archiso(), 60 * MIB, 400 * GIB, 27 * GIB, ROOT_MIN)
            .expect("room for both");
        assert_eq!(
            plan.room_for_root + plan.consumes_from_freed_region(),
            27 * GIB
        );
    }

    #[test]
    fn a_staging_partition_respects_the_minimum_size() {
        let tiny = PayloadSize {
            kernel: MIB,
            initramfs: MIB,
            root_image: MIB,
        };
        assert!(partition_size(tiny) >= MIN_STAGING_BYTES);
    }

    #[test]
    fn the_staging_offset_never_overruns_an_unaligned_region() {
        let (free_start, freed) = (400 * GIB + 3, 100 * GIB);
        let plan = StagingPlan::decide(archiso(), 0, free_start, freed, ROOT_MIN).expect("fits");
        let Location::Partition { offset, size } = plan.location else {
            panic!("expected a partition");
        };
        assert!(offset + size <= free_start + freed);
        assert_eq!(free_start + plan.room_for_root, offset);
        assert_eq!(offset % ALIGNMENT_BYTES, 0);
    }
}
