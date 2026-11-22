//! A drag-to-resize partition bar: the system partition drawn to scale, split by a handle
//! into what the current system keeps and what CrownOS gets.
//!
//! Pointer drag (with the grab point preserved), click-to-jump, scroll and keyboard (arrows,
//! Shift for ten steps, Page Up/Down, Home/End once the bar has been clicked) all move the
//! same snapped value, and the handle eases to every new position.

mod geometry;
mod glide;
mod hatch;
mod layer;
mod layout;
mod outline;
mod paint;
mod view;
mod widget;

#[cfg(test)]
mod snapshots;

pub use geometry::ResizeBounds;
pub use layout::HEIGHT;
pub use view::partition_editor;
