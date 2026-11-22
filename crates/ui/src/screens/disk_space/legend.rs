//! The colour swatch tying a name to its side of the bar.

use iced::widget::text::IntoFragment;
use iced::widget::{container, row};
use iced::{Alignment, Background, Element};
use migration_theme::TextStyle;
use migration_theme::palette::MUTED_STRONG;
use migration_theme::spacing::{LABEL_GAP, RADIUS_SWATCH, SWATCH_SIZE};

use crate::message::Message;
use crate::screens::surface::filled;

pub fn named_swatch<'a>(
    swatch: impl Into<Background>,
    name: impl IntoFragment<'a>,
) -> Element<'a, Message> {
    let fill = swatch.into();
    row![
        container("")
            .width(SWATCH_SIZE)
            .height(SWATCH_SIZE)
            .style(move |_| filled(fill, RADIUS_SWATCH)),
        TextStyle::Body.text(name).color(MUTED_STRONG),
    ]
    .spacing(LABEL_GAP)
    .align_y(Alignment::Center)
    .into()
}
