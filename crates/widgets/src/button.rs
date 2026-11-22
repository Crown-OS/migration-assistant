use crate::accent_fill::accent_gradient;
use iced::alignment::Vertical;
use iced::widget::button::{Button, Status, Style};
use iced::widget::text::IntoFragment;
use iced::{Background, Border, Color, Length, Radians};
use migration_theme::palette::{
    ACCENT, ACCENT_FG, FAINT, FOREGROUND, MUTED_STRONG, PRIMARY_DISABLED, RULE_MARK,
};
use migration_theme::spacing::{
    BUTTON_HEIGHT, BUTTON_PADDING_HORIZONTAL, BUTTON_SMALL_HEIGHT, BUTTON_SMALL_PADDING_HORIZONTAL,
    RADIUS_BUTTON, RADIUS_BUTTON_SMALL,
};
use migration_theme::{TextStyle, accent};
use std::f32::consts::PI;

const PRIMARY_HOVER_OPACITY: f32 = 0.85;
const TINT_OPACITY: f32 = 0.18;

/// The button looks the footer and the size presets use. A button without an `on_press`
/// message is drawn disabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Ghost,
    Tinted,
    Small,
}

impl ButtonKind {
    pub const ALL: [Self; 4] = [Self::Primary, Self::Ghost, Self::Tinted, Self::Small];

    const fn is_small(self) -> bool {
        matches!(self, Self::Tinted | Self::Small)
    }

    fn style(self, status: Status) -> Style {
        let (background, text_color): (Option<Background>, Color) = match (self, status) {
            (Self::Primary, Status::Disabled) => (Some(PRIMARY_DISABLED.into()), FAINT),
            (Self::Primary, Status::Hovered | Status::Pressed) => (
                Some(ACCENT.scale_alpha(PRIMARY_HOVER_OPACITY).into()),
                ACCENT_FG,
            ),
            (Self::Primary, Status::Active) => (Some(ACCENT.into()), ACCENT_FG),
            (Self::Tinted, Status::Disabled) => (None, RULE_MARK),
            (Self::Tinted, _) => (
                Some(accent_gradient(Radians(PI), TINT_OPACITY)),
                accent().highlight,
            ),
            (Self::Ghost | Self::Small, Status::Disabled) => (None, RULE_MARK),
            (Self::Ghost | Self::Small, Status::Hovered | Status::Pressed) => (None, FOREGROUND),
            (Self::Ghost | Self::Small, Status::Active) => (None, MUTED_STRONG),
        };
        let radius = if self.is_small() {
            RADIUS_BUTTON_SMALL
        } else {
            RADIUS_BUTTON
        };
        Style {
            background,
            text_color,
            border: Border::default().rounded(radius),
            ..Style::default()
        }
    }
}

/// A pill button labelled `label`, hugging its text.
pub fn button<'a, Message: 'a>(
    label: impl IntoFragment<'a>,
    kind: ButtonKind,
) -> Button<'a, Message> {
    let (text_style, height, padding) = if kind.is_small() {
        (
            TextStyle::ButtonSmall,
            BUTTON_SMALL_HEIGHT,
            BUTTON_SMALL_PADDING_HORIZONTAL,
        )
    } else {
        (TextStyle::Button, BUTTON_HEIGHT, BUTTON_PADDING_HORIZONTAL)
    };
    Button::new(
        text_style
            .text(label)
            .height(Length::Fill)
            .align_y(Vertical::Center),
    )
    .height(height)
    .padding([0.0, padding])
    .style(move |_, status| kind.style(status))
}
