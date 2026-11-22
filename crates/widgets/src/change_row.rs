use iced::widget::text::IntoFragment;
use iced::widget::{container, row};
use iced::{Border, Element, Length};
use migration_theme::palette::{CARD, HAIRLINE_ON_CARD, MUTED_STRONG, NUMBER_BADGE};
use migration_theme::spacing::{
    BORDER_WIDTH, CHANGE_BADGE_SIZE, RADIUS_CARD, ROW_GAP, ROW_PADDING_HORIZONTAL,
    ROW_PADDING_VERTICAL,
};
use migration_theme::{TextStyle, accent};

/// `MA/Change Row`: one numbered line of the plan summary.
pub fn change_row<'a, Message: 'a>(
    number: usize,
    change: impl IntoFragment<'a>,
) -> Element<'a, Message> {
    let badge = container(
        TextStyle::CaptionStrong
            .text(number.to_string())
            .color(accent().highlight),
    )
    .center(CHANGE_BADGE_SIZE)
    .style(|_| container::Style {
        background: Some(NUMBER_BADGE.into()),
        border: Border::default().rounded(CHANGE_BADGE_SIZE / 2.0),
        ..container::Style::default()
    });
    container(
        row![
            badge,
            TextStyle::Body
                .text(change)
                .color(MUTED_STRONG)
                .width(Length::Fill),
        ]
        .spacing(ROW_GAP),
    )
    .padding([
        ROW_PADDING_VERTICAL + BORDER_WIDTH,
        ROW_PADDING_HORIZONTAL + BORDER_WIDTH,
    ])
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(CARD.into()),
        border: Border {
            color: HAIRLINE_ON_CARD,
            width: BORDER_WIDTH,
            radius: RADIUS_CARD.into(),
        },
        ..container::Style::default()
    })
    .into()
}
