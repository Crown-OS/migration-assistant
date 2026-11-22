mod passed;

use iced::Element;
use iced::widget::{Column, container};
use migration_app::Machine;
use migration_preflight::Severity;
use migration_theme::spacing::{BODY_GAP_TIGHT, LIST_GAP};
use migration_util::bytes::format_bytes;
use migration_widgets::chrome::page;
use migration_widgets::{StageState, Tone, callout, stage_row};

use super::scroll::quiet_scroll;
use crate::layout::STAGE_ROW_WIDTH;
use crate::message::Message;
use crate::state::AppState;
use passed::passed_checks;

pub fn view<P>(state: &AppState<P>) -> Element<'_, Message> {
    let machine = state.machine.as_ref();
    let blocked = machine.is_some_and(|machine| machine.report.is_blocked());
    let no_room =
        machine.is_some_and(|machine| !machine.report.is_blocked() && !machine.can_install());
    let lead = if blocked {
        "Something has to change before CrownOS can be installed."
    } else if no_room {
        "There is not enough free space on this PC."
    } else {
        "This PC is ready."
    };

    let mut callouts: Vec<Element<'_, Message>> = machine
        .into_iter()
        .flat_map(|machine| machine.report.at_least(Severity::Note))
        .map(|finding| {
            let tone = match finding.severity {
                Severity::Blocker => Tone::Danger,
                Severity::Warning => Tone::Warning,
                Severity::Note => Tone::Neutral,
            };
            callout(tone, &finding.title).body(&finding.detail).into()
        })
        .collect();
    callouts.extend(
        machine
            .filter(|_| no_room)
            .map(|machine| capacity_warning(machine, &state.os_name)),
    );

    let body = match machine {
        Some(machine) if callouts.is_empty() => passed_list(machine, &state.os_name),
        _ => Column::with_children(callouts).spacing(BODY_GAP_TIGHT),
    };
    page("Checking this PC", lead, quiet_scroll(body))
}

fn passed_list<'a>(machine: &Machine, os_name: &'a str) -> Column<'a, Message> {
    Column::with_children(passed_checks(machine, os_name).into_iter().enumerate().map(
        |(index, check)| {
            container(stage_row(StageState::Done, index + 1, check.title).caption(check.area))
                .width(STAGE_ROW_WIDTH)
                .into()
        },
    ))
    .spacing(LIST_GAP)
}

fn capacity_warning<'a>(machine: &Machine, os_name: &str) -> Element<'a, Message> {
    callout(Tone::Danger, "Not enough free space")
        .body(format!(
            "CrownOS needs at least {}, and at most {} can be freed on this PC. Deleting files in \
             {os_name} will make more available.",
            format_bytes(machine.min_allocation()),
            format_bytes(machine.max_allocation()),
        ))
        .into()
}
