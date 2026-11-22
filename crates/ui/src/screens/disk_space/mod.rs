//! The one real question: how much of the drive CrownOS gets, answered on a to-scale
//! partition editor with presets and an exact size field beside it.

mod controls;
mod legend;
mod overview;
mod summary;

use iced::Element;
use iced::widget::column;
use migration_theme::spacing::{BODY_GAP, CARD_GAP};
use migration_widgets::chrome::page;
use migration_widgets::{Tone, callout};

use crate::message::Message;
use crate::state::AppState;

const TITLE: &str = "How much room should CrownOS get?";
const BORROWED_NOTE: &str =
    "The striped end holds the installer for now. CrownOS gets it back after setup.";

pub fn view<P>(state: &AppState<P>) -> Element<'_, Message> {
    let Some(machine) = &state.machine else {
        return page(TITLE, "This PC has not been checked.", column![]);
    };
    let allocation = state.allocation;
    let borrowed_note =
        (machine.staging_bytes() > 0).then(|| callout(Tone::Neutral, BORROWED_NOTE));
    page(
        TITLE,
        format!(
            "Drag the divider, pick a preset or type a size. {} keeps everything it is using now.",
            state.os_name
        ),
        column![
            column![
                summary::view(machine, allocation, &state.os_name),
                overview::view(machine, allocation),
            ]
            .spacing(CARD_GAP),
            controls::view(state),
        ]
        .push(borrowed_note)
        .spacing(BODY_GAP),
    )
}
