use crownuikit::layouts::wizard::wizard_page;
use crownuikit::widgets::{Tone, callout};
use xilem::WidgetView;
use xilem::masonry::properties::types::AsUnit as _;
use xilem::view::{CrossAxisAlignment, flex_col};

use crate::app::Machine;
use crate::preflight::Severity;
use crate::ui::state::AppState;
use crate::ui::style::SPACE_MD;
use crate::util::bytes::format_bytes;

pub fn view(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let machine = state.machine.as_ref();
    let blocked = machine.is_some_and(|machine| machine.report.is_blocked());
    let no_room =
        machine.is_some_and(|machine| !machine.report.is_blocked() && !machine.can_install());
    let subtitle = if blocked {
        "Something has to change before CrownOS can be installed."
    } else if no_room {
        "There is not enough free space on this PC."
    } else {
        "This PC is ready."
    };

    let findings: Vec<_> = machine
        .into_iter()
        .flat_map(|machine| machine.report.at_least(Severity::Note))
        .map(|finding| {
            let tone = match finding.severity {
                Severity::Blocker => Tone::Danger,
                Severity::Warning => Tone::Warning,
                Severity::Note => Tone::Neutral,
            };
            callout(tone, finding.title.clone())
                .body(finding.detail.clone())
                .view()
        })
        .collect();
    let capacity = machine
        .filter(|_| no_room)
        .map(|machine| capacity_warning(machine, &state.os_name));

    wizard_page(
        "Checking this PC",
        Some(subtitle),
        flex_col((findings, capacity))
            .gap(SPACE_MD.px())
            .cross_axis_alignment(CrossAxisAlignment::Fill),
    )
}

fn capacity_warning(machine: &Machine, os_name: &str) -> impl WidgetView<AppState> + use<> {
    callout(Tone::Danger, "Not enough free space")
        .body(format!(
            "CrownOS needs at least {}, and at most {} can be freed on this PC. Deleting files in \
             {os_name} will make more available.",
            format_bytes(machine.min_allocation()),
            format_bytes(machine.max_allocation()),
        ))
        .view()
}
