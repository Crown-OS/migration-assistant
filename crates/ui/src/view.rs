use iced::Element;
use migration_widgets::chrome::frame;

use crate::message::Message;
use crate::state::AppState;
use crate::{footer, screens};

/// The whole window for the current state.
pub fn view<P>(state: &AppState<P>) -> Element<'_, Message> {
    frame(screens::page(state), footer::view(state))
}
