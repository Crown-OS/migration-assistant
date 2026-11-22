use crownuikit::config::theme;
use crownuikit::layouts::wizard::wizard_page;
use crownuikit::widgets::{Tone, callout};
use xilem::WidgetView;
use xilem::masonry::properties::types::AsUnit as _;
use xilem::view::{CrossAxisAlignment, FlexSpacer, flex_col, prose};

use crate::ui::state::AppState;
use crate::ui::style::{DETAIL_TEXT, SPACE_MD};
use crate::util::bytes::format_bytes;

pub fn view(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let theme = theme();
    let os = &state.os_name;
    let detail = state.success.as_ref().map_or_else(String::new, |success| {
        format!(
            "{} was set aside for CrownOS, and the installer was copied to {}.",
            format_bytes(success.allocated_bytes),
            success.staged_to,
        )
    });

    wizard_page(
        "Restart to finish installing CrownOS",
        Some("Everything is ready. The next restart starts the CrownOS installer."),
        flex_col((
            callout(Tone::Success, "This PC is ready to restart")
                .body(format!(
                    "When you restart, the CrownOS installer starts automatically and finishes the \
                     install. It will ask you for a username and password then. Afterwards you can \
                     choose between CrownOS and {os} every time this PC starts."
                ))
                .view(),
            FlexSpacer::Fixed(SPACE_MD.px()),
            prose(detail)
                .text_size(DETAIL_TEXT)
                .text_color(theme.text.muted),
            FlexSpacer::Fixed(SPACE_MD.px()),
            callout(Tone::Neutral, "If you do not restart now")
                .body(
                    "Nothing is lost. The CrownOS installer runs on the next restart whenever that \
                     happens, and only that once.",
                )
                .view(),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Fill),
    )
}
