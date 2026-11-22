use crate::icon::{Icon, icon};
use iced::widget::{Button, center, row, text_input};
use iced::{Alignment, Border, Color, Element};
use migration_theme::TextStyle;
use migration_theme::palette::{
    CARD, FOREGROUND, HAIRLINE_ON_CARD, MUTED, MUTED_STRONG, SWEEP_RED,
};
use migration_theme::spacing::{
    BORDER_WIDTH, BUTTON_HEIGHT, BUTTON_ICON_SIZE, FIELD_PADDING_HORIZONTAL, INVALID_BORDER_WIDTH,
    LABEL_GAP, RADIUS_BUTTON, RADIUS_FIELD, STEPPER_FIELD_WIDTH,
};

const UNIT: &str = "GB";
const SELECTION_OPACITY: f32 = 0.35;

/// Whether the typed size is one the editor accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Validity {
    Valid,
    Invalid,
}

/// Which way a stepper button moves the size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepDirection {
    Less,
    More,
}

fn step_button<'a, Message: Clone + 'a>(glyph: Icon, on_press: Message) -> Button<'a, Message> {
    Button::new(center(icon(glyph, BUTTON_ICON_SIZE, MUTED_STRONG)))
        .width(BUTTON_HEIGHT)
        .height(BUTTON_HEIGHT)
        .padding(0)
        .on_press(on_press)
        .style(|_, _| iced::widget::button::Style {
            background: Some(CARD.into()),
            border: Border {
                color: HAIRLINE_ON_CARD,
                width: BORDER_WIDTH,
                radius: RADIUS_BUTTON.into(),
            },
            ..iced::widget::button::Style::default()
        })
}

fn field_border(validity: Validity) -> Border {
    let (color, width) = match validity {
        Validity::Valid => (HAIRLINE_ON_CARD, BORDER_WIDTH),
        Validity::Invalid => (SWEEP_RED, INVALID_BORDER_WIDTH),
    };
    Border {
        color,
        width,
        radius: RADIUS_FIELD.into(),
    }
}

/// `MA/Size Stepper`: minus, an editable size in GB, plus.
pub fn size_stepper<'a, Message: Clone + 'a>(
    value: &str,
    validity: Validity,
    on_edit: impl Fn(String) -> Message + 'a,
    on_submit: Message,
    on_step: impl Fn(StepDirection) -> Message,
) -> Element<'a, Message> {
    let body = TextStyle::Body;
    let vertical_padding = (BUTTON_HEIGHT - body.line_height()) / 2.0;
    let field = text_input("", value)
        .on_input(on_edit)
        .on_submit(on_submit)
        .font(body.font())
        .size(body.size())
        .line_height(iced::Pixels(body.line_height()))
        .padding([vertical_padding, FIELD_PADDING_HORIZONTAL])
        .width(STEPPER_FIELD_WIDTH)
        .style(move |_, _| text_input::Style {
            background: CARD.into(),
            border: field_border(validity),
            icon: MUTED,
            placeholder: MUTED,
            value: FOREGROUND,
            selection: Color::WHITE.scale_alpha(SELECTION_OPACITY),
        });
    row![
        step_button(Icon::Minus, on_step(StepDirection::Less)),
        field,
        TextStyle::Caption.text(UNIT).color(MUTED),
        step_button(Icon::Plus, on_step(StepDirection::More)),
    ]
    .spacing(LABEL_GAP)
    .align_y(Alignment::Center)
    .into()
}
