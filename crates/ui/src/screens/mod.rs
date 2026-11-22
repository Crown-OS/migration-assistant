//! One module per wizard screen.

mod checks;
mod disk_space;
mod done;
mod failed;
mod review;
mod scroll;
mod surface;
mod welcome;
mod working;

use iced::Element;

use crate::message::Message;
use crate::state::{AppState, Screen};

/// The current screen's title, lead and body.
pub fn page<P>(state: &AppState<P>) -> Element<'_, Message> {
    match state.screen {
        Screen::Welcome => welcome::view(state),
        Screen::Checks => checks::view(state),
        Screen::DiskSpace => disk_space::view(state),
        Screen::Review => review::view(state),
        Screen::Working => working::view(state),
        Screen::Done => done::view(state),
        Screen::Failed => failed::view(state),
    }
}
