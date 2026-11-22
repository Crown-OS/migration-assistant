use blinc_icons::icons;
use crownuikit::config::theme;
use crownuikit::layouts::wizard::wizard_page;
use crownuikit::widgets::{Tone, callout, icon};
use xilem::WidgetView;
use xilem::masonry::properties::types::AsUnit as _;
use xilem::view::{CrossAxisAlignment, FlexSpacer, flex_col, flex_row, prose, sized_box};

use crate::ui::state::AppState;
use crate::ui::style::{BODY_TEXT, ICON_SIZE, SPACE_LG, SPACE_MD, SPACE_SM};

pub fn view(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let theme = theme();
    let changes: Vec<_> = state
        .plan
        .iter()
        .flat_map(|plan| plan.summary(&state.os_name))
        .map(|line| {
            flex_row((
                sized_box(
                    icon(icons::CHEVRON_RIGHT)
                        .size(ICON_SIZE)
                        .color(theme.accent.end),
                )
                .width(ICON_SIZE.px())
                .height(ICON_SIZE.px()),
                prose(line).text_size(BODY_TEXT).text_color(theme.text.body),
            ))
            .gap(SPACE_SM.px())
            .cross_axis_alignment(CrossAxisAlignment::Start)
        })
        .collect();
    let error = state.plan_error.clone().map(|error| {
        callout(Tone::Danger, "This cannot be done")
            .body(error)
            .view()
    });

    wizard_page(
        "Ready to make these changes",
        Some("Nothing has been changed yet. This is the last chance to stop."),
        flex_col((
            flex_col(changes)
                .gap(SPACE_MD.px())
                .cross_axis_alignment(CrossAxisAlignment::Fill),
            FlexSpacer::Fixed(SPACE_LG.px()),
            error,
            callout(
                Tone::Warning,
                "Back up anything you cannot lose before continuing",
            )
            .body(
                "Resizing a drive is safe in normal use and the running system does the work \
                     itself, but it is still a change to the drive holding your files. A power cut \
                     during it can lose data. If this PC is a laptop, leave it plugged in.",
            )
            .view(),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Fill),
    )
}
