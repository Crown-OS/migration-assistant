use iced::widget::container;
use iced::{Background, Border, Color};
use migration_theme::palette::{CARD, CARD_BORDER_ON_CARD};
use migration_theme::spacing::{BORDER_WIDTH, RADIUS_CARD};

/// The faintly outlined card behind the welcome steps and the install progress.
pub fn card(_: &iced::Theme) -> container::Style {
    container::Style {
        background: Some(CARD.into()),
        border: Border {
            color: CARD_BORDER_ON_CARD,
            width: BORDER_WIDTH,
            radius: RADIUS_CARD.into(),
        },
        ..container::Style::default()
    }
}

/// A borderless rounded fill.
pub fn filled(fill: impl Into<Background>, radius: f32) -> container::Style {
    container::Style {
        background: Some(fill.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
        ..container::Style::default()
    }
}
