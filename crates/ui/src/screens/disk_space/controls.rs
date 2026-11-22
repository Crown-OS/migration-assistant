//! Presets on the left, an exact size with steppers on the right.

use iced::alignment::Horizontal;
use iced::widget::{Row, column, row, space};
use iced::{Alignment, Element};
use migration_app::Preset;
use migration_theme::TextStyle;
use migration_theme::palette::SWEEP_RED;
use migration_theme::spacing::{LABEL_GAP, PRESET_GAP};
use migration_widgets::{ButtonKind, StepDirection, Validity, button, size_stepper};

use crate::message::Message;
use crate::state::AppState;

pub fn view<P>(state: &AppState<P>) -> Element<'_, Message> {
    let active = state.active_preset();
    let presets = Row::with_children(Preset::ALL.into_iter().map(|preset| {
        let kind = if active == Some(preset) {
            ButtonKind::Tinted
        } else {
            ButtonKind::Small
        };
        button(preset.label(), kind)
            .on_press(Message::ApplyPreset(preset))
            .into()
    }))
    .spacing(PRESET_GAP);

    let error = state.allocation_entry_error();
    let validity = if error.is_some() {
        Validity::Invalid
    } else {
        Validity::Valid
    };
    let stepper = size_stepper(
        &state.allocation_entry,
        validity,
        Message::EditAllocationEntry,
        Message::CommitAllocationEntry,
        |direction| {
            Message::StepAllocation(match direction {
                StepDirection::Less => -1,
                StepDirection::More => 1,
            })
        },
    );

    column![row![presets, space::horizontal(), stepper].align_y(Alignment::Center)]
        .push(error.map(|error| TextStyle::Caption.text(error).color(SWEEP_RED)))
        .spacing(LABEL_GAP)
        .align_x(Horizontal::Right)
        .into()
}
