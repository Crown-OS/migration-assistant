use crate::icon::{Icon, icon};
use iced::widget::text::{Fragment, IntoFragment};
use iced::widget::{Column, container, row};
use iced::{Border, Element, Length};
use migration_theme::TextStyle;
use migration_theme::palette::{BORDER_STRONG_ON_CARD, CARD, FOREGROUND, MUTED_STRONG};
use migration_theme::spacing::{
    BORDER_WIDTH, CALLOUT_ICON_SIZE, CALLOUT_PADDING, LINE_GAP, RADIUS_CARD, ROW_GAP,
};

/// Which finding a callout reports; as drawn, only the icon changes with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Success,
    Warning,
    Danger,
}

impl Tone {
    pub const ALL: [Self; 4] = [Self::Neutral, Self::Success, Self::Warning, Self::Danger];

    const fn icon(self) -> Icon {
        match self {
            Self::Neutral => Icon::Info,
            Self::Success => Icon::CircleCheck,
            Self::Warning => Icon::TriangleAlert,
            Self::Danger => Icon::CircleAlert,
        }
    }
}

/// `MA/Callout`: a card with a tone icon, a title and an optional body.
pub struct Callout<'a> {
    tone: Tone,
    title: Fragment<'a>,
    body: Option<Fragment<'a>>,
}

pub fn callout<'a>(tone: Tone, title: impl IntoFragment<'a>) -> Callout<'a> {
    Callout {
        tone,
        title: title.into_fragment(),
        body: None,
    }
}

impl<'a> Callout<'a> {
    #[must_use]
    pub fn body(mut self, body: impl IntoFragment<'a>) -> Self {
        self.body = Some(body.into_fragment());
        self
    }
}

impl<'a, Message: 'a> From<Callout<'a>> for Element<'a, Message> {
    fn from(callout: Callout<'a>) -> Self {
        let lines = Column::new()
            .push(TextStyle::Heading.text(callout.title).color(FOREGROUND))
            .push(
                callout
                    .body
                    .map(|body| TextStyle::Body.text(body).color(MUTED_STRONG)),
            )
            .spacing(LINE_GAP)
            .width(Length::Fill);
        container(
            row![
                icon(callout.tone.icon(), CALLOUT_ICON_SIZE, MUTED_STRONG),
                lines
            ]
            .spacing(ROW_GAP),
        )
        .padding(CALLOUT_PADDING + BORDER_WIDTH)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(CARD.into()),
            border: Border {
                color: BORDER_STRONG_ON_CARD,
                width: BORDER_WIDTH,
                radius: RADIUS_CARD.into(),
            },
            ..container::Style::default()
        })
        .into()
    }
}
