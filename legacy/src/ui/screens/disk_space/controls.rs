//! Presets on the left, an exact size with steppers on the right.

use blinc_icons::icons;
use crownuikit::config::theme;
use crownuikit::widgets::{ButtonSize, ButtonVariant, button, icon_button, text_input};
use xilem::WidgetView;
use xilem::masonry::properties::types::AsUnit as _;
use xilem::style::Style as _;
use xilem::view::{CrossAxisAlignment, FlexSpacer, flex_col, flex_row, label};

use crate::app::{Machine, Preset};
use crate::ui::state::AppState;
use crate::ui::style::{CAPTION_TEXT, DETAIL_TEXT, SIZE_ENTRY_WIDTH, SPACE_SM, SPACE_XS};

pub fn view(state: &AppState, machine: &Machine) -> impl WidgetView<AppState> + use<> {
    let theme = theme();
    let active = state.active_preset();
    let presets: Vec<_> = Preset::ALL
        .into_iter()
        .map(|preset| {
            button(preset.label(), move |state: &mut AppState| {
                state.apply_preset(preset)
            })
            .variant(if active == Some(preset) {
                ButtonVariant::Tinted
            } else {
                ButtonVariant::Ghost
            })
            .size(ButtonSize::Small)
        })
        .collect();

    let size_entry = flex_row((
        icon_button(
            icons::MINUS,
            "Less space for CrownOS",
            |state: &mut AppState| {
                state.step_allocation(-1);
            },
        )
        .disabled(state.allocation <= machine.min_allocation()),
        text_input(
            state.allocation_entry.clone(),
            |state: &mut AppState, text: String| state.edit_allocation_entry(text),
        )
        .on_submit(|state: &mut AppState, _: String| state.commit_allocation_entry())
        .width(SIZE_ENTRY_WIDTH),
        label("GB").text_size(DETAIL_TEXT).color(theme.text.muted),
        icon_button(
            icons::PLUS,
            "More space for CrownOS",
            |state: &mut AppState| {
                state.step_allocation(1);
            },
        )
        .disabled(state.allocation >= machine.max_allocation()),
    ))
    .gap(SPACE_XS.px())
    .cross_axis_alignment(CrossAxisAlignment::Center);

    let error = state.allocation_entry_error().map(|error| {
        label(error)
            .text_size(CAPTION_TEXT)
            .color(theme.status.danger)
    });

    flex_col((
        flex_row((
            flex_row(presets).gap(SPACE_XS.px()),
            FlexSpacer::Flex(1.0),
            size_entry,
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center),
        error,
    ))
    .gap(SPACE_SM.px())
    .cross_axis_alignment(CrossAxisAlignment::End)
}
