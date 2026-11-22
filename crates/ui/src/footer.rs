//! The Back/Continue buttons under every screen.

use iced::Element;
use migration_widgets::chrome::{FooterAction, footer};

use crate::message::Message;
use crate::state::{AppState, Screen};

pub fn view<P>(state: &AppState<P>) -> Element<'_, Message> {
    let screen = state.screen;
    let secondary_label = if screen.is_finished() {
        "Close"
    } else {
        "Back"
    };
    let secondary_enabled = screen.previous().is_some() || screen.is_finished();
    footer(
        screen.wizard_step(),
        FooterAction::new(
            secondary_label,
            secondary_enabled.then_some(Message::Retreat),
        ),
        FooterAction::new(
            primary_label(screen),
            state.can_advance().then_some(Message::Advance),
        ),
    )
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
