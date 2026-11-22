use iced::widget::text::IntoFragment;
use iced::widget::{column, container, row};
use iced::{Alignment, Background, Border, Element};
use migration_theme::TextStyle;
use migration_theme::palette::{MUTED, MUTED_STRONG};
use migration_theme::spacing::{LABEL_GAP, LEGEND_LINE_GAP, RADIUS_SWATCH, SWATCH_SIZE};

/// `MA/Legend Entry`: a swatch filled with `swatch`, a label and its size.
pub fn legend_entry<'a, Message: 'a>(
    swatch: impl Into<Background>,
    label: impl IntoFragment<'a>,
    value: impl IntoFragment<'a>,
) -> Element<'a, Message> {
    let fill = swatch.into();
    row![
        container("")
            .width(SWATCH_SIZE)
            .height(SWATCH_SIZE)
            .style(move |_| container::Style {
                background: Some(fill),
                border: Border::default().rounded(RADIUS_SWATCH),
                ..container::Style::default()
            }),
        column![
            TextStyle::Caption.text(label).color(MUTED_STRONG),
            TextStyle::Caption.text(value).color(MUTED),
        ]
        .spacing(LEGEND_LINE_GAP),
    ]
    .spacing(LABEL_GAP)
    .align_y(Alignment::Center)
    .into()
}
