//! Iced widgets for the `MA/*` Figma components and the wizard window chrome.

mod accent_fill;
mod button;
mod callout;
mod change_row;
pub mod chrome;
mod icon;
mod legend_entry;
mod size_stepper;
mod spinner;
mod stage_row;
mod step_progress;

#[cfg(test)]
mod snapshots;

pub use accent_fill::accent_gradient;
pub use button::{ButtonKind, button};
pub use callout::{Callout, Tone, callout};
pub use change_row::change_row;
pub use icon::{Icon, icon};
pub use legend_entry::legend_entry;
pub use size_stepper::{StepDirection, Validity, size_stepper};
pub use spinner::spinner;
pub use stage_row::{StageRow, StageState, stage_row};
pub use step_progress::{WizardStep, step_progress};
