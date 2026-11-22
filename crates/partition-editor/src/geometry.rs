//! Mapping between bytes, bar fractions and pixels. Pure, so every edge is tested.

use migration_util::bytes::snap;

/// What the editor divides, in bytes. `allocation` values are CrownOS's share, taken from
/// the partition's far end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResizeBounds {
    /// Size of the partition being divided.
    pub total: u64,
    /// What the current system's files occupy.
    pub used: u64,
    pub min: u64,
    pub max: u64,
    /// The part of the allocation lent to the temporary installer, at the far end.
    pub borrowed: u64,
    pub step: u64,
}

impl ResizeBounds {
    pub fn snap(&self, allocation: u64) -> u64 {
        snap(allocation, self.step, self.min, self.max)
    }

    /// `steps` whole steps more (positive) or less (negative) for CrownOS.
    pub fn stepped(&self, allocation: u64, steps: i64) -> u64 {
        let delta = self.step.saturating_mul(steps.unsigned_abs());
        self.snap(if steps >= 0 {
            allocation.saturating_add(delta)
        } else {
            allocation.saturating_sub(delta)
        })
    }

    /// Where `offset` bytes from the partition's start falls along the bar.
    pub fn fraction_of(&self, offset: u64) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        (offset as f64 / self.total as f64).clamp(0.0, 1.0)
    }

    pub fn divider_fraction(&self, allocation: u64) -> f64 {
        self.fraction_of(self.total.saturating_sub(allocation))
    }

    /// The snapped allocation for a divider placed at `fraction`.
    pub fn allocation_at(&self, fraction: f64) -> u64 {
        let host_keeps = (fraction.clamp(0.0, 1.0) * self.total as f64) as u64;
        self.snap(self.total.saturating_sub(host_keeps))
    }
}

/// The bar's horizontal extent in widget pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Track {
    pub left: f64,
    pub right: f64,
}

impl Track {
    pub fn width(&self) -> f64 {
        (self.right - self.left).max(0.0)
    }

    pub fn x(&self, fraction: f64) -> f64 {
        self.left + fraction * self.width()
    }

    pub fn fraction(&self, x: f64) -> f64 {
        if self.width() <= 0.0 {
            return 0.0;
        }
        ((x - self.left) / self.width()).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use migration_util::bytes::GIB;

    const BOUNDS: ResizeBounds = ResizeBounds {
        total: 500 * GIB,
        used: 180 * GIB,
        min: 26 * GIB,
        max: 280 * GIB,
        borrowed: 2 * GIB,
        step: GIB,
    };

    #[test]
    fn the_divider_sits_where_the_host_share_ends() {
        assert_eq!(BOUNDS.divider_fraction(100 * GIB), 0.8);
        assert_eq!(BOUNDS.divider_fraction(0), 1.0);
    }

    #[test]
    fn placing_the_divider_round_trips_through_the_allocation() {
        for allocation in [26 * GIB, 100 * GIB, 280 * GIB] {
            let fraction = BOUNDS.divider_fraction(allocation);
            assert_eq!(BOUNDS.allocation_at(fraction), allocation);
        }
    }

    #[test]
    fn the_divider_cannot_leave_the_allowed_range() {
        assert_eq!(BOUNDS.allocation_at(0.0), BOUNDS.max);
        assert_eq!(BOUNDS.allocation_at(1.0), BOUNDS.min);
        assert_eq!(BOUNDS.allocation_at(-3.0), BOUNDS.max);
    }

    #[test]
    fn stepping_moves_whole_steps_and_stops_at_the_ends() {
        assert_eq!(BOUNDS.stepped(100 * GIB, 1), 101 * GIB);
        assert_eq!(BOUNDS.stepped(100 * GIB, -10), 90 * GIB);
        assert_eq!(BOUNDS.stepped(BOUNDS.max, 5), BOUNDS.max);
        assert_eq!(BOUNDS.stepped(BOUNDS.min, -5), BOUNDS.min);
    }

    #[test]
    fn the_track_maps_pixels_both_ways_and_clamps() {
        let track = Track {
            left: 10.0,
            right: 110.0,
        };
        assert_eq!(track.x(0.25), 35.0);
        assert_eq!(track.fraction(35.0), 0.25);
        assert_eq!(track.fraction(-50.0), 0.0);
        assert_eq!(track.fraction(500.0), 1.0);
        assert_eq!(
            Track {
                left: 5.0,
                right: 5.0
            }
            .fraction(5.0),
            0.0
        );
    }
}
