//! Clamping the user's requested allocation into what the system partition can give up.

use thiserror::Error;

use super::{Partition, SupportedSize};
use crate::util::bytes::{GIB, format_bytes};

/// Free space the current system keeps above its own minimum, so it stays usable.
pub const HOST_HEADROOM_BYTES: u64 = 20 * GIB;

/// The smallest CrownOS install worth attempting.
pub const MIN_LINUX_BYTES: u64 = 24 * GIB;

/// A validated shrink; holding one is the proof the bounds were checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShrinkPlan {
    pub current_size: u64,
    pub new_size: u64,
    pub freed_bytes: u64,
    /// Where the freed region begins: the partition's new end.
    pub free_start: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ShrinkError {
    #[error(
        "The system partition cannot be shrunk. Its filesystem may not support it, or it may be \
         in a state (a pending disk check, a paused encryption change) that has to be resolved \
         first."
    )]
    NotResizable,
    #[error(
        "{} is more than can be freed. The most available here is {}, which keeps {} free for \
         the current system.",
        format_bytes(*.requested), format_bytes(*.available), format_bytes(HOST_HEADROOM_BYTES)
    )]
    TooLarge { requested: u64, available: u64 },
    #[error(
        "{} is not enough for CrownOS; at least {} is needed.",
        format_bytes(*.requested), format_bytes(*.minimum)
    )]
    TooSmall { requested: u64, minimum: u64 },
    #[error(
        "There is not enough free space on this disk to install CrownOS. At most {} could be \
         freed, and {} is needed. Free up some space and try again.",
        format_bytes(*.available), format_bytes(MIN_LINUX_BYTES)
    )]
    NoRoom { available: u64 },
}

impl ShrinkPlan {
    pub fn new(
        partition: &Partition,
        supported: SupportedSize,
        requested: u64,
    ) -> Result<Self, ShrinkError> {
        if supported.max == 0 || supported.max < supported.min {
            return Err(ShrinkError::NotResizable);
        }
        let available = Self::max_allocatable(partition, supported);
        if available < MIN_LINUX_BYTES {
            return Err(ShrinkError::NoRoom { available });
        }
        if requested < MIN_LINUX_BYTES {
            return Err(ShrinkError::TooSmall {
                requested,
                minimum: MIN_LINUX_BYTES,
            });
        }
        if requested > available {
            return Err(ShrinkError::TooLarge {
                requested,
                available,
            });
        }

        let new_size = partition.size - requested;
        Ok(Self {
            current_size: partition.size,
            new_size,
            freed_bytes: requested,
            free_start: partition.offset + new_size,
        })
    }

    /// The largest allocation that still leaves [`HOST_HEADROOM_BYTES`] above the minimum.
    pub fn max_allocatable(partition: &Partition, supported: SupportedSize) -> u64 {
        partition
            .size
            .saturating_sub(supported.min.saturating_add(HOST_HEADROOM_BYTES))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::model::fixtures::host_partition;

    fn supported(min: u64, max: u64) -> SupportedSize {
        SupportedSize { min, max }
    }

    #[test]
    fn a_reasonable_request_is_honored_exactly() {
        let partition = host_partition(500 * GIB);
        let plan =
            ShrinkPlan::new(&partition, supported(200 * GIB, 500 * GIB), 100 * GIB).expect("fits");
        assert_eq!(plan.freed_bytes, 100 * GIB);
        assert_eq!(plan.new_size, 400 * GIB);
        assert_eq!(plan.current_size, 500 * GIB);
        assert_eq!(plan.free_start, partition.offset + 400 * GIB);
    }

    #[test]
    fn the_headroom_is_reserved() {
        let partition = host_partition(500 * GIB);
        let bounds = supported(200 * GIB, 500 * GIB);
        assert_eq!(ShrinkPlan::max_allocatable(&partition, bounds), 280 * GIB);
        assert!(ShrinkPlan::new(&partition, bounds, 280 * GIB).is_ok());
        assert_eq!(
            ShrinkPlan::new(&partition, bounds, 281 * GIB),
            Err(ShrinkError::TooLarge {
                requested: 281 * GIB,
                available: 280 * GIB
            })
        );
    }

    #[test]
    fn a_request_below_the_minimum_is_refused_not_rounded() {
        let partition = host_partition(500 * GIB);
        assert_eq!(
            ShrinkPlan::new(&partition, supported(200 * GIB, 500 * GIB), 10 * GIB),
            Err(ShrinkError::TooSmall {
                requested: 10 * GIB,
                minimum: MIN_LINUX_BYTES
            })
        );
    }

    #[test]
    fn no_room_is_reported_whatever_was_requested() {
        let partition = host_partition(250 * GIB);
        let bounds = supported(240 * GIB, 250 * GIB);
        assert_eq!(ShrinkPlan::max_allocatable(&partition, bounds), 0);
        for requested in [GIB, MIN_LINUX_BYTES, 900 * GIB] {
            assert_eq!(
                ShrinkPlan::new(&partition, bounds, requested),
                Err(ShrinkError::NoRoom { available: 0 })
            );
        }
    }

    #[test]
    fn an_unresizable_partition_is_refused() {
        let partition = host_partition(500 * GIB);
        for bounds in [supported(0, 0), supported(400 * GIB, 100 * GIB)] {
            assert_eq!(
                ShrinkPlan::new(&partition, bounds, 100 * GIB),
                Err(ShrinkError::NotResizable)
            );
        }
    }

    #[test]
    fn a_tiny_partition_does_not_underflow() {
        let partition = host_partition(GIB);
        assert_eq!(
            ShrinkPlan::max_allocatable(&partition, supported(GIB, GIB)),
            0
        );
    }

    #[test]
    fn errors_name_the_lever_the_user_can_pull() {
        let message = ShrinkError::TooLarge {
            requested: 300 * GIB,
            available: 280 * GIB,
        }
        .to_string();
        assert!(
            message.contains("300 GB") && message.contains("280 GB"),
            "{message}"
        );
    }
}
