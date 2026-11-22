//! A drag-to-resize partition bar: the system partition drawn to scale, split by a handle
//! into what the current system keeps and what CrownOS gets.
//!
//! Pointer drag (with the grab point preserved), click-to-jump, scroll, keyboard (arrows,
//! Shift for ten steps, Page Up/Down, Home/End) and assistive Increment/Decrement all move
//! the same snapped value, and the handle springs to every new position.

mod geometry;
mod paint;
mod view;
mod widget;

pub use geometry::ResizeBounds;
pub use view::partition_editor;
