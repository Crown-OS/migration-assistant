use iced::widget::scrollable;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::{Element, Length};

use crate::message::Message;

/// A list that scrolls when it overflows the body, without drawing a scrollbar the frames lack.
pub fn quiet_scroll<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    scrollable(content)
        .direction(Direction::Vertical(Scrollbar::hidden()))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
