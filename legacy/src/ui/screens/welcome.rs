use crownuikit::config::theme;
use crownuikit::layouts::wizard::wizard_page;
use crownuikit::widgets::{Tone, callout};
use xilem::WidgetView;
use xilem::masonry::properties::types::AsUnit as _;
use xilem::view::{CrossAxisAlignment, FlexSpacer, flex_col, prose};

use crate::APP_NAME;
use crate::payload::Source;
use crate::ui::state::AppState;
use crate::ui::style::{BODY_TEXT, DETAIL_TEXT, SPACE_SM, SPACE_XS};

pub fn view(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let theme = theme();
    let os = &state.os_name;
    let payload_line = state.payload.as_deref().map_or_else(
        || "No CrownOS installation files were found.".to_owned(),
        Source::describe,
    );
    let error = state.survey_error.clone().map(|error| {
        callout(Tone::Danger, "This PC could not be checked")
            .body(error)
            .view()
    });

    wizard_page(
        format!("Install CrownOS alongside {os}"),
        Some(format!(
            "CrownOS will be set up next to {os}. You choose how much room it gets, and {os} keeps \
             everything it is using now."
        )),
        flex_col((
            prose(format!(
                "{APP_NAME} makes room on this PC's drive, copies the CrownOS installer onto it, \
                 and asks the PC to start that installer once on the next restart. {os} is not \
                 removed, and if anything goes wrong the restart after that boots {os} exactly as \
                 it does today."
            ))
            .text_size(BODY_TEXT)
            .text_color(theme.text.body),
            FlexSpacer::Fixed(SPACE_SM.px()),
            prose(payload_line)
                .text_size(DETAIL_TEXT)
                .text_color(theme.text.muted),
            error,
        ))
        .gap(SPACE_XS.px())
        .cross_axis_alignment(CrossAxisAlignment::Start),
    )
}
