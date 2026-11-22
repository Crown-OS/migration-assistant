//! Where each part of the editor sits, in canvas pixels, as drawn in `MA/Partition Editor`.

use iced::Rectangle;
use migration_theme::spacing::{RADIUS_BAR, RADIUS_HANDLE};

use crate::geometry::{ResizeBounds, Track};

pub const HEIGHT: f32 = 92.0;
pub const BAR_TOP: f32 = 8.0;
pub const BAR_HEIGHT: f32 = 56.0;
pub const BAR_RADIUS: f32 = RADIUS_BAR;
pub const HANDLE_WIDTH: f32 = 2.0 * RADIUS_HANDLE;
pub const HANDLE_HEIGHT: f32 = BAR_HEIGHT + 2.0 * BAR_TOP;
pub const HANDLE_RADIUS: f32 = RADIUS_HANDLE;
/// Extra pointer slop either side of the handle, so it is easy to grab.
pub const HANDLE_GRAB_SLOP: f32 = 10.0;
pub const RAIL_CENTER: f32 = 84.0;
pub const RAIL_THICKNESS: f32 = 2.0;
pub const RAIL_END_RADIUS: f32 = 3.0;
pub const RAIL_CURRENT_RADIUS: f32 = 4.5;
/// The installer's slice is small against a whole disk; it stays as wide as the bar's
/// rounded end all the same.
pub const MIN_INSTALLER_WIDTH: f32 = BAR_RADIUS;

pub fn track(width: f32) -> Track {
    Track {
        left: 0.0,
        right: f64::from(width),
    }
}

pub fn bar(width: f32) -> Rectangle {
    Rectangle::new([0.0, BAR_TOP].into(), [width, BAR_HEIGHT].into())
}

pub fn over_handle(x: f32, divider_x: f32) -> bool {
    (x - divider_x).abs() <= HANDLE_WIDTH / 2.0 + HANDLE_GRAB_SLOP
}

/// Pixel positions along the bar for one set of bounds.
#[derive(Debug, Clone, Copy)]
pub struct Scale {
    track: Track,
    bounds: ResizeBounds,
}

impl Scale {
    pub fn new(bounds: ResizeBounds, width: f32) -> Self {
        Self {
            track: track(width),
            bounds,
        }
    }

    pub fn at(&self, offset: u64) -> f32 {
        self.fraction_x(self.bounds.fraction_of(offset))
    }

    pub fn fraction_x(&self, fraction: f64) -> f32 {
        self.track.x(fraction) as f32
    }

    pub fn divider_x(&self, allocation: u64) -> f32 {
        self.fraction_x(self.bounds.divider_fraction(allocation))
    }

    pub fn allocation_under(&self, x: f32) -> u64 {
        self.bounds.allocation_at(self.track.fraction(f64::from(x)))
    }

    /// Where the host's guaranteed headroom ends: the divider at `max`.
    pub fn floor_x(&self) -> f32 {
        self.at(self.bounds.total.saturating_sub(self.bounds.max))
    }

    /// The divider at `min`.
    pub fn ceiling_x(&self) -> f32 {
        self.at(self.bounds.total.saturating_sub(self.bounds.min))
    }

    pub fn used_x(&self) -> f32 {
        self.at(self.bounds.used)
    }

    /// Where the installer's borrowed slice begins, or `None` when nothing is borrowed.
    pub fn borrowed_x(&self, right: f32) -> Option<f32> {
        (self.bounds.borrowed > 0).then(|| {
            self.at(self.bounds.total.saturating_sub(self.bounds.borrowed))
                .min(right - MIN_INSTALLER_WIDTH)
        })
    }
}
