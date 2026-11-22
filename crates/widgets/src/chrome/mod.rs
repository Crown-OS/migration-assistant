//! The wizard window: backdrop glow, page header and body, and the footer.

mod footer;
mod frame;
mod glow;
mod page;

pub use footer::{FooterAction, footer};
pub use frame::frame;
pub use glow::glow;
pub use page::page;
