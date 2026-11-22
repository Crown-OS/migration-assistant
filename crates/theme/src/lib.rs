//! Design tokens for the Migration Assistant: colours, type, spacing and the `iced` theme.
//!
//! Every widget reads its look from here, so changing a token restyles the whole UI.

mod accent;
pub mod palette;
pub mod spacing;
mod theme;
mod tracked_text;
mod typography;

#[cfg(test)]
mod snapshots;

pub use accent::{Accent, accent};
#[cfg(feature = "crownos-config")]
pub use accent::{accent_for, accent_from_config};
pub use theme::{theme, window_background};
pub use tracked_text::TrackedText;
pub use typography::{FONT, INTER, TextStyle};
