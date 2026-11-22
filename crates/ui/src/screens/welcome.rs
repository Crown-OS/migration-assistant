use iced::widget::text::IntoFragment;
use iced::widget::{Row, column, container, row};
use iced::{Alignment, Color, Element, Length};
use migration_theme::TextStyle;
use migration_theme::palette::{
    ACCENT_FG, FOREGROUND, MUTED, TILE_BLUE, TILE_MAGENTA, TILE_ORANGE,
};
use migration_theme::spacing::{
    BODY_GAP, BORDER_WIDTH, CARD_GAP, CARD_PADDING, LABEL_GAP, RADIUS_TILE, ROW_GAP,
    TILE_ICON_SIZE, TILE_SIZE,
};
use migration_util::text::sentence_case;
use migration_widgets::chrome::page;
use migration_widgets::{Icon, Tone, callout, icon};

use super::surface::{card, filled};
use crate::layout::PAYLOAD_ICON_SIZE;
use crate::message::Message;
use crate::state::AppState;

const NO_PAYLOAD: &str = "No CrownOS installation files were found.";

pub fn view<P>(state: &AppState<P>) -> Element<'_, Message> {
    let os = &state.os_name;
    let body: Element<'_, Message> = match &state.survey_error {
        Some(error) => callout(Tone::Danger, "This PC could not be checked")
            .body(sentence_case(error))
            .into(),
        None => column![steps(os), payload_line(state.payload_origin.as_deref())]
            .spacing(BODY_GAP)
            .into(),
    };
    page(
        format!("Install CrownOS alongside {os}"),
        format!(
            "CrownOS will be set up next to {os}. You choose how much room it gets, and {os} keeps \
             everything it is using now."
        ),
        body,
    )
}

fn steps(os: &str) -> Element<'_, Message> {
    Row::with_children([
        step_card(
            TILE_ORANGE,
            Icon::HardDrive,
            "1. Make room",
            format!("{os} gives up the space you choose."),
        ),
        step_card(
            TILE_BLUE,
            Icon::Download,
            "2. Copy the installer",
            "The CrownOS installer is placed on this drive.",
        ),
        step_card(
            TILE_MAGENTA,
            Icon::RefreshCw,
            "3. Restart once",
            "The next restart opens the installer.",
        ),
    ])
    .spacing(CARD_GAP)
    .into()
}

fn step_card<'a>(
    tile: Color,
    glyph: Icon,
    heading: &'a str,
    description: impl IntoFragment<'a>,
) -> Element<'a, Message> {
    container(
        column![
            container(icon(glyph, TILE_ICON_SIZE, ACCENT_FG))
                .center(TILE_SIZE)
                .style(move |_| filled(tile, RADIUS_TILE)),
            TextStyle::Heading.text(heading).color(FOREGROUND),
            TextStyle::Body.text(description).color(MUTED),
        ]
        .spacing(ROW_GAP),
    )
    .padding(CARD_PADDING + BORDER_WIDTH)
    .width(Length::Fill)
    .style(card)
    .into()
}

fn payload_line(origin: Option<&str>) -> Element<'_, Message> {
    row![
        icon(Icon::Package, PAYLOAD_ICON_SIZE, MUTED),
        TextStyle::Body
            .text(origin.unwrap_or(NO_PAYLOAD))
            .color(MUTED),
    ]
    .spacing(LABEL_GAP)
    .align_y(Alignment::Center)
    .into()
}
