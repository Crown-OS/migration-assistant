use std::borrow::Cow;

use iced::Element;
use iced::widget::column;
use migration_theme::TextStyle;
use migration_theme::palette::MUTED;
use migration_theme::spacing::BODY_GAP_TIGHT;
use migration_util::APP_NAME;
use migration_util::text::sentence_case;
use migration_widgets::chrome::page;
use migration_widgets::{Tone, callout};

use crate::message::Message;
use crate::state::AppState;

const UNKNOWN_PROBLEM: &str = "An unknown problem occurred.";

pub fn view<P>(state: &AppState<P>) -> Element<'_, Message> {
    let os = &state.os_name;
    let failure = state.failure.as_ref();
    let message = failure.map_or(UNKNOWN_PROBLEM, |failure| failure.message.as_str());
    let what_went_wrong = match state.progress.stage {
        Some(stage) => Cow::Owned(format!("{} failed: {message}", stage.label())),
        None => sentence_case(message),
    };
    let undone = failure
        .filter(|failure| !failure.rolled_back.is_empty())
        .map(|failure| {
            callout(Tone::Neutral, "What was undone").body(failure.rolled_back.join("; "))
        });
    page(
        "CrownOS could not be set up",
        format!("{os} has not been changed in any way that stops it starting."),
        column![callout(Tone::Danger, "What went wrong").body(what_went_wrong)]
            .push(undone)
            .push(
                TextStyle::Body
                    .text(format!(
                        "{os} still starts normally. Any space already freed stays unused. Reclaim \
                         it with a partition editor, or run {APP_NAME} again."
                    ))
                    .color(MUTED),
            )
            .spacing(BODY_GAP_TIGHT),
    )
}
