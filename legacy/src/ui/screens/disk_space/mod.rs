//! The one real question: how much of the drive CrownOS gets, answered on a to-scale
//! partition editor with presets and an exact size field beside it.

mod controls;
mod legend;
mod overview;
mod summary;

use crownuikit::layouts::wizard::wizard_page;
use crownuikit::widgets::{Tone, callout};
use xilem::masonry::properties::types::AsUnit as _;
use xilem::view::{CrossAxisAlignment, FlexSpacer, flex_col};
use xilem::{AnyWidgetView, WidgetView as _};

use crate::APP_NAME;
use crate::app::{ALLOCATION_STEP_BYTES, Machine};
use crate::ui::state::AppState;
use crate::ui::style::{SPACE_LG, SPACE_MD, SPACE_SM};
use crate::ui::widgets::{ResizeBounds, partition_editor};
use crate::util::bytes::format_bytes;

const TITLE: &str = "How much room should CrownOS get?";

pub fn view(state: &AppState) -> Box<AnyWidgetView<AppState>> {
    let Some(machine) = &state.machine else {
        return wizard_page(TITLE, Some("This PC has not been checked."), flex_col(())).boxed();
    };
    let allocation = state.allocation;
    let borrowed = machine.staging_bytes();
    let borrowed_note = (borrowed > 0).then(|| {
        callout(Tone::Neutral, "Some of this is borrowed, then given back")
            .body(format!(
                "The striped end holds the CrownOS installer, because this PC's EFI partition is \
                 too small for it. {APP_NAME} lends it {} of CrownOS's space, and the installer \
                 frees it again once it has finished.",
                format_bytes(borrowed),
            ))
            .view()
    });

    wizard_page(
        TITLE,
        Some(format!(
            "Drag the divider, pick a preset or type a size. {} keeps everything it is using now.",
            state.os_name
        )),
        flex_col((
            summary::view(machine, allocation, &state.os_name),
            FlexSpacer::Fixed(SPACE_SM.px()),
            partition_editor(
                resize_bounds(machine),
                allocation,
                |state: &mut AppState, bytes: u64| state.set_allocation(bytes),
            ),
            FlexSpacer::Fixed(SPACE_SM.px()),
            controls::view(state, machine),
            FlexSpacer::Fixed(SPACE_LG.px()),
            overview::view(machine, allocation, &state.os_name),
            FlexSpacer::Fixed(SPACE_MD.px()),
            borrowed_note,
        ))
        .cross_axis_alignment(CrossAxisAlignment::Fill),
    )
    .boxed()
}

fn resize_bounds(machine: &Machine) -> ResizeBounds {
    ResizeBounds {
        total: machine.host.size,
        used: machine.host_used(),
        min: machine.min_allocation(),
        max: machine.max_allocation(),
        borrowed: machine.staging_bytes(),
        step: ALLOCATION_STEP_BYTES,
    }
}
