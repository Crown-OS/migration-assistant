use crownuikit::config::theme;
use crownuikit::layouts::wizard::wizard_page;
use crownuikit::widgets::{divider, progress};
use xilem::WidgetView;
use xilem::masonry::properties::types::AsUnit as _;
use xilem::style::Style as _;
use xilem::view::{CrossAxisAlignment, FlexSpacer, flex_col, label};

use crate::ui::state::AppState;
use crate::ui::style::{CAPTION_TEXT, PROGRESS_WIDTH, SPACE_LG, SPACE_MD, SPACE_SM, STAGE_TEXT};

const VISIBLE_LOG_LINES: usize = 6;

pub fn view(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let theme = theme();
    let progress_state = &state.progress;
    let stage = progress_state
        .stage
        .map_or("Starting…", |stage| stage.label());
    let recent: Vec<_> = progress_state
        .log
        .iter()
        .rev()
        .take(VISIBLE_LOG_LINES)
        .map(|line| {
            label(line.clone())
                .text_size(CAPTION_TEXT)
                .color(theme.text.muted)
        })
        .collect();

    wizard_page(
        "Setting up CrownOS",
        Some("This can take a few minutes. Please leave this PC on."),
        flex_col((
            label(stage).text_size(STAGE_TEXT).color(theme.text.primary),
            FlexSpacer::Fixed(SPACE_MD.px()),
            progress(progress_state.fraction).width(PROGRESS_WIDTH),
            FlexSpacer::Fixed(SPACE_SM.px()),
            label(progress_state.detail.clone())
                .text_size(CAPTION_TEXT)
                .color(theme.text.muted),
            FlexSpacer::Fixed(SPACE_LG.px()),
            divider(),
            FlexSpacer::Fixed(SPACE_MD.px()),
            flex_col(recent).cross_axis_alignment(CrossAxisAlignment::Start),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Fill),
    )
}
