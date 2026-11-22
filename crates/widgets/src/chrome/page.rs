use iced::widget::text::IntoFragment;
use iced::widget::{column, container};
use iced::{Element, Length};
use migration_theme::TextStyle;
use migration_theme::palette::{FOREGROUND, MUTED_STRONG};
use migration_theme::spacing::{LABEL_GAP, SECTION_GAP};

/// A screen's `MA/Title` and `MA/Lead` over its body, which fills and clips to the rest.
pub fn page<'a, Message: 'a>(
    title: impl IntoFragment<'a>,
    lead: impl IntoFragment<'a>,
    body: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![
        column![
            TextStyle::Title.text(title).color(FOREGROUND),
            TextStyle::Lead.text(lead).color(MUTED_STRONG),
        ]
        .spacing(LABEL_GAP),
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true),
    ]
    .spacing(SECTION_GAP)
    .height(Length::Fill)
    .into()
}
