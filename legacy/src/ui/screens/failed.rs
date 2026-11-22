use crownuikit::config::theme;
use crownuikit::layouts::wizard::wizard_page;
use crownuikit::widgets::{Tone, callout};
use xilem::WidgetView;
use xilem::masonry::properties::types::AsUnit as _;
use xilem::view::{CrossAxisAlignment, FlexSpacer, flex_col, prose};

use crate::APP_NAME;
use crate::ui::state::{AppState, Failure};
use crate::ui::style::{DETAIL_TEXT, SPACE_MD};

pub fn view(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let theme = theme();
    let os = &state.os_name;
    let Failure {
        message,
        rolled_back,
    } = state.failure.clone().unwrap_or_else(|| Failure {
        message: "An unknown problem occurred.".to_owned(),
        rolled_back: Vec::new(),
    });
    let undone = (!rolled_back.is_empty()).then(|| {
        callout(Tone::Neutral, "What was undone")
            .body(rolled_back.join("; "))
            .view()
    });

    wizard_page(
        "CrownOS could not be set up",
        Some(format!("{os} has not been changed in any way that stops it starting.")),
        flex_col((
            callout(Tone::Danger, "What went wrong").body(message).view(),
            FlexSpacer::Fixed(SPACE_MD.px()),
            undone,
            FlexSpacer::Fixed(SPACE_MD.px()),
            prose(format!(
                "This PC still starts {os} normally. If space was freed on the drive before the \
                 problem happened, it is left unallocated and {os} will not use it. You can reclaim \
                 it with a partition editor, or run {APP_NAME} again."
            ))
            .text_size(DETAIL_TEXT)
            .text_color(theme.text.muted),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Fill),
    )
}
