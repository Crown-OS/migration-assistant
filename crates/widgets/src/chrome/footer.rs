use crate::button::{ButtonKind, button};
use crate::step_progress::{WizardStep, step_progress};
use iced::widget::text::{Fragment, IntoFragment};
use iced::widget::{row, space};
use iced::{Alignment, Element, Length};
use migration_theme::spacing::BUTTON_GAP;

/// A footer button's label and the message it sends; `None` draws it disabled.
pub struct FooterAction<'a, Message> {
    label: Fragment<'a>,
    on_press: Option<Message>,
}

impl<'a, Message> FooterAction<'a, Message> {
    pub fn new(label: impl IntoFragment<'a>, on_press: Option<Message>) -> Self {
        Self {
            label: label.into_fragment(),
            on_press,
        }
    }

    fn into_button(self, kind: ButtonKind) -> Element<'a, Message>
    where
        Message: Clone + 'a,
    {
        button(self.label, kind)
            .on_press_maybe(self.on_press)
            .into()
    }
}

/// The step rail on the left, the ghost `secondary` and the `primary` button on the right.
pub fn footer<'a, Message: Clone + 'a>(
    step: WizardStep,
    secondary: FooterAction<'a, Message>,
    primary: FooterAction<'a, Message>,
) -> Element<'a, Message> {
    row![
        step_progress(step),
        space::horizontal(),
        row![
            secondary.into_button(ButtonKind::Ghost),
            primary.into_button(ButtonKind::Primary),
        ]
        .spacing(BUTTON_GAP)
        .align_y(Alignment::Center),
    ]
    .width(Length::Fill)
    .align_y(Alignment::End)
    .into()
}
