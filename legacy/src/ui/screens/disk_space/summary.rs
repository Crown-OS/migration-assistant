//! The two sides of the divider, named and sized, updating live as it moves.

use crownuikit::config::theme;
use xilem::masonry::properties::types::AsUnit as _;
use xilem::style::Style as _;
use xilem::view::{CrossAxisAlignment, FlexSpacer, flex_col, flex_row, label};
use xilem::{Color, WidgetView};

use super::legend::swatch;
use crate::app::Machine;
use crate::ui::state::AppState;
use crate::ui::style::{CAPTION_TEXT, DETAIL_TEXT, HEADLINE_TEXT, SPACE_SM, SPACE_XS};
use crate::util::bytes::format_bytes;

pub fn view(
    machine: &Machine,
    allocation: u64,
    os_name: &str,
) -> impl WidgetView<AppState> + use<> {
    let theme = theme();
    let host_keeps = machine.host.size.saturating_sub(allocation);
    let host_used = machine.host_used();
    flex_row((
        side(
            os_name.to_owned(),
            theme.text.muted,
            host_keeps,
            format!(
                "{} in use · {} free",
                format_bytes(host_used),
                format_bytes(host_keeps.saturating_sub(host_used))
            ),
            CrossAxisAlignment::Start,
        ),
        FlexSpacer::Flex(1.0),
        side(
            "CrownOS".to_owned(),
            theme.accent.end,
            allocation,
            format!(
                "{} to {} possible",
                format_bytes(machine.min_allocation()),
                format_bytes(machine.max_allocation())
            ),
            CrossAxisAlignment::End,
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::End)
}

fn side(
    name: String,
    color: Color,
    bytes: u64,
    detail: String,
    alignment: CrossAxisAlignment,
) -> impl WidgetView<AppState> + use<> {
    let theme = theme();
    flex_col((
        flex_row((
            swatch(color),
            label(name).text_size(DETAIL_TEXT).color(theme.text.body),
        ))
        .gap(SPACE_SM.px())
        .cross_axis_alignment(CrossAxisAlignment::Center),
        label(format_bytes(bytes))
            .text_size(HEADLINE_TEXT)
            .color(theme.text.primary),
        label(detail)
            .text_size(CAPTION_TEXT)
            .color(theme.text.muted),
    ))
    .gap(SPACE_XS.px())
    .cross_axis_alignment(alignment)
}
