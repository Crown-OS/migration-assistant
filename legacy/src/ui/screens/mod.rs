//! One module per wizard screen.

mod checks;
mod disk_space;
mod done;
mod failed;
mod review;
mod welcome;
mod working;

use xilem::{AnyWidgetView, WidgetView as _};

use super::state::{AppState, Screen};

pub fn body(state: &AppState) -> Box<AnyWidgetView<AppState>> {
    match state.screen {
        Screen::Welcome => welcome::view(state).boxed(),
        Screen::Checks => checks::view(state).boxed(),
        Screen::DiskSpace => disk_space::view(state),
        Screen::Review => review::view(state).boxed(),
        Screen::Working => working::view(state).boxed(),
        Screen::Done => done::view(state).boxed(),
        Screen::Failed => failed::view(state).boxed(),
    }
}
