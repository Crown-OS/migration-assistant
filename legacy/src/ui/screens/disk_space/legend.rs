//! Colour swatches tying text to the parts of the bars they describe.

use crownuikit::config::theme;
use xilem::masonry::properties::types::AsUnit as _;
use xilem::style::Style as _;
use xilem::view::{CrossAxisAlignment, flex_col, flex_row, label, sized_box};
use xilem::{Color, WidgetView};

use crate::ui::state::AppState;
use crate::ui::style::{CAPTION_TEXT, SPACE_SM, SWATCH_RADIUS, SWATCH_SIZE};
use crate::util::bytes::format_bytes;

pub fn swatch(color: Color) -> impl WidgetView<AppState> + use<> {
    sized_box(flex_col(()))
        .width(SWATCH_SIZE.px())
        .height(SWATCH_SIZE.px())
        .background_color(color)
        .corner_radius(SWATCH_RADIUS)
}

pub fn entry(text: String, color: Color, bytes: u64) -> impl WidgetView<AppState> + use<> {
    let theme = theme();
    flex_row((
        swatch(color),
        flex_col((
            label(text).text_size(CAPTION_TEXT).color(theme.text.body),
            label(format_bytes(bytes))
                .text_size(CAPTION_TEXT)
                .color(theme.text.muted),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start),
    ))
    .gap(SPACE_SM.px())
    .cross_axis_alignment(CrossAxisAlignment::Center)
}
