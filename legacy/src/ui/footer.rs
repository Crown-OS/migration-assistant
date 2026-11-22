//! The Back/Continue buttons.

use crownuikit::layouts::wizard::wizard_footer;
use crownuikit::widgets::{ButtonVariant, button};
use xilem::WidgetView;

use super::state::{AppState, Screen};

pub fn footer(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let screen = state.screen;
    let secondary = button(
        if screen.is_finished() {
            "Close"
        } else {
            "Back"
        },
        |state: &mut AppState| state.retreat(),
    )
    .variant(ButtonVariant::Ghost)
    .disabled(screen.previous().is_none() && !screen.is_finished());

    let primary = button(primary_label(screen), |state: &mut AppState| {
        state.advance()
    })
    .variant(ButtonVariant::Primary)
    .disabled(!state.can_advance());

    wizard_footer(secondary, primary)
}

const fn primary_label(screen: Screen) -> &'static str {
    match screen {
        Screen::Welcome | Screen::Checks | Screen::DiskSpace => "Continue",
        Screen::Review => "Make these changes",
        Screen::Working => "Working…",
        Screen::Done => "Restart now",
        Screen::Failed => "Close",
    }
}
