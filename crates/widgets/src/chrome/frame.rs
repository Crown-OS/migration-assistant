use super::glow::glow;
use iced::widget::{column, container, stack};
use iced::{Border, Element, Length};
use migration_theme::palette::BORDER_STRONG;
use migration_theme::spacing::{BORDER_WIDTH, RADIUS_WINDOW, SECTION_GAP, WINDOW_PADDING};

/// The whole window: the glow behind a page and its footer inside the window's hairline ring,
/// stretching with the window.
pub fn frame<'a, Message: 'a>(
    page: impl Into<Element<'a, Message>>,
    footer: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    stack![
        glow(),
        container(
            column![page.into(), footer.into()]
                .spacing(SECTION_GAP)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding(WINDOW_PADDING + BORDER_WIDTH)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            border: Border {
                color: BORDER_STRONG,
                width: BORDER_WIDTH,
                radius: RADIUS_WINDOW.into(),
            },
            ..container::Style::default()
        }),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}
