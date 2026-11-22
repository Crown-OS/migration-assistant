use crate::accent_fill::accent_gradient;
use crate::icon::{Icon, icon};
use crate::spinner::spinner;
use iced::widget::text::{Fragment, IntoFragment};
use iced::widget::{column, container, row};
use iced::{Alignment, Background, Border, Color, Element, Length, Radians};
use migration_theme::palette::{
    ACTIVE_BADGE, ACTIVE_WASH, CARD, FOREGROUND, HAIRLINE_ON_CARD, MUTED, RULE,
};
use migration_theme::spacing::{
    BORDER_WIDTH, LINE_GAP, RADIUS_CARD, ROW_GAP, ROW_PADDING_HORIZONTAL, ROW_PADDING_VERTICAL,
    STAGE_BADGE_SIZE,
};
use migration_theme::{TextStyle, accent};
use std::f32::consts::FRAC_PI_2;

const CHECK_SIZE: f32 = 14.0;
const SPINNER_SIZE: f32 = 15.0;

/// Where one install stage (or preflight check) stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageState {
    Done,
    Active,
    Pending,
}

impl StageState {
    pub const ALL: [Self; 3] = [Self::Done, Self::Active, Self::Pending];

    pub const fn caption(self) -> &'static str {
        match self {
            Self::Done => "Done",
            Self::Active => "In progress…",
            Self::Pending => "Waiting",
        }
    }
}

/// `MA/Stage Row`: a badge, the stage title and a status caption.
pub struct StageRow<'a> {
    state: StageState,
    number: usize,
    title: Fragment<'a>,
    caption: Fragment<'a>,
}

/// A row for stage `number`, whose caption defaults to the state's own wording.
pub fn stage_row<'a>(
    state: StageState,
    number: usize,
    title: impl IntoFragment<'a>,
) -> StageRow<'a> {
    StageRow {
        state,
        number,
        title: title.into_fragment(),
        caption: state.caption().into_fragment(),
    }
}

impl<'a> StageRow<'a> {
    #[must_use]
    pub fn caption(mut self, caption: impl IntoFragment<'a>) -> Self {
        self.caption = caption.into_fragment();
        self
    }
}

fn badge<'a, Message: 'a>(state: StageState, number: usize) -> Element<'a, Message> {
    let (content, fill): (Element<'a, Message>, Background) = match state {
        StageState::Done => (
            icon(Icon::Check, CHECK_SIZE, FOREGROUND).into(),
            accent_gradient(Radians(FRAC_PI_2), 1.0),
        ),
        StageState::Active => (spinner(SPINNER_SIZE), ACTIVE_BADGE.into()),
        StageState::Pending => (
            TextStyle::CaptionStrong
                .text(number.to_string())
                .color(MUTED)
                .into(),
            RULE.into(),
        ),
    };
    container(content)
        .center(STAGE_BADGE_SIZE)
        .style(move |_| container::Style {
            background: Some(fill),
            border: Border::default().rounded(STAGE_BADGE_SIZE / 2.0),
            ..container::Style::default()
        })
        .into()
}

fn surface(fill: Color, border: Color) -> container::Style {
    container::Style {
        background: Some(fill.into()),
        border: Border {
            color: border,
            width: BORDER_WIDTH,
            radius: RADIUS_CARD.into(),
        },
        ..container::Style::default()
    }
}

impl<'a, Message: 'a> From<StageRow<'a>> for Element<'a, Message> {
    fn from(stage: StageRow<'a>) -> Self {
        let (title_color, caption_color) = match stage.state {
            StageState::Done => (FOREGROUND, MUTED),
            StageState::Active => (FOREGROUND, accent().end),
            StageState::Pending => (MUTED, MUTED),
        };
        let content = container(
            row![
                badge(stage.state, stage.number),
                column![
                    TextStyle::Heading.text(stage.title).color(title_color),
                    TextStyle::Body.text(stage.caption).color(caption_color),
                ]
                .spacing(LINE_GAP)
                .width(Length::Fill),
            ]
            .spacing(ROW_GAP)
            .align_y(Alignment::Center),
        )
        .padding([
            ROW_PADDING_VERTICAL + BORDER_WIDTH,
            ROW_PADDING_HORIZONTAL + BORDER_WIDTH,
        ])
        .width(Length::Fill);
        match stage.state {
            StageState::Active => {
                container(content.style(|_| surface(ACTIVE_WASH, Color::TRANSPARENT)))
                    .style(|_| surface(CARD, accent().highlight))
            }
            StageState::Done | StageState::Pending => {
                content.style(|_| surface(CARD, HAIRLINE_ON_CARD))
            }
        }
        .into()
    }
}
