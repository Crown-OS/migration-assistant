use iced::Element;
use iced::widget::{Column, column};
use migration_theme::spacing::{BODY_GAP, BODY_GAP_TIGHT, LABEL_GAP};
use migration_util::text::sentence_case;
use migration_widgets::chrome::page;
use migration_widgets::{Callout, Tone, callout, change_row};

use crate::message::Message;
use crate::state::AppState;

pub fn view<P>(state: &AppState<P>) -> Element<'_, Message> {
    let body = match (&state.plan, &state.plan_error) {
        (Some(plan), _) => column![
            Column::with_children(
                plan.summary(&state.os_name)
                    .into_iter()
                    .enumerate()
                    .map(|(index, change)| change_row(index + 1, change)),
            )
            .spacing(LABEL_GAP),
            backup_warning(),
        ]
        .spacing(BODY_GAP),
        (None, error) => column![]
            .push(error.as_deref().map(|error| {
                callout(Tone::Danger, "This cannot be done").body(sentence_case(error))
            }))
            .push(backup_warning())
            .spacing(BODY_GAP_TIGHT),
    };
    page(
        "Ready to make these changes",
        "Nothing has been changed yet. This is the last chance to stop.",
        body,
    )
}

fn backup_warning() -> Callout<'static> {
    callout(
        Tone::Warning,
        "Back up anything you cannot lose before continuing",
    )
    .body(
        "Resizing a drive is safe in normal use and the running system does the work itself, but \
         it is still a change to the drive holding your files. A power cut during it can lose \
         data. If this PC is a laptop, leave it plugged in.",
    )
}
