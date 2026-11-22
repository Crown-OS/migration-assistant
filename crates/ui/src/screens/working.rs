use std::f32::consts::FRAC_PI_2;

use iced::widget::{Column, column, container, progress_bar, row};
use iced::{Alignment, Border, Element, Length, Radians};
use migration_app::Stage;
use migration_theme::palette::{FOREGROUND, MUTED, RULE};
use migration_theme::spacing::{
    BODY_GAP, BORDER_WIDTH, CARD_GAP, CARD_PADDING, LINE_GAP, LIST_GAP, PROGRESS_TRACK_HEIGHT,
    RADIUS_PROGRESS,
};
use migration_theme::{TextStyle, accent};
use migration_widgets::accent_gradient;
use migration_widgets::chrome::page;
use migration_widgets::{StageState, stage_row};

use super::scroll::quiet_scroll;
use super::surface::card;
use crate::layout::{STAGE_ROW_WIDTH, VISIBLE_LOG_LINES};
use crate::message::Message;
use crate::state::{AppState, InstallProgress};

const STARTING: &str = "Starting…";

pub fn view<P>(state: &AppState<P>) -> Element<'_, Message> {
    let progress = &state.progress;
    page(
        "Setting up CrownOS",
        "This can take a few minutes. Please leave this PC on.",
        column![
            progress_card(progress),
            quiet_scroll(
                column![stage_list(progress.stage), recent_log(progress)].spacing(BODY_GAP)
            ),
        ]
        .spacing(BODY_GAP),
    )
}

fn progress_card(progress: &InstallProgress) -> Element<'_, Message> {
    let title = progress.stage.map_or(STARTING, Stage::label);
    let detail = (!progress.detail.is_empty() && progress.detail != title)
        .then(|| TextStyle::Body.text(&progress.detail).color(MUTED));
    let percent = format!("{:.0}%", progress.fraction * 100.0);
    container(
        column![
            row![
                column![TextStyle::Heading.text(title).color(FOREGROUND)]
                    .push(detail)
                    .spacing(LINE_GAP)
                    .width(Length::Fill),
                TextStyle::Stat.text(percent).color(accent().end),
            ]
            .align_y(Alignment::Center),
            progress_bar(0.0..=1.0, progress.fraction as f32)
                .girth(PROGRESS_TRACK_HEIGHT)
                .style(|_| progress_bar::Style {
                    background: RULE.into(),
                    bar: accent_gradient(Radians(FRAC_PI_2), 1.0),
                    border: Border::default().rounded(RADIUS_PROGRESS),
                }),
        ]
        .spacing(CARD_GAP),
    )
    .padding(CARD_PADDING + BORDER_WIDTH)
    .width(Length::Fill)
    .style(card)
    .into()
}

fn stage_list<'a>(current: Option<Stage>) -> Element<'a, Message> {
    let current_index = current.and_then(|stage| Stage::ALL.iter().position(|&each| each == stage));
    Column::with_children(Stage::ALL.into_iter().enumerate().map(|(index, stage)| {
        let state = match current_index {
            Some(active) if index < active => StageState::Done,
            Some(active) if index == active => StageState::Active,
            _ => StageState::Pending,
        };
        container(stage_row(state, index + 1, stage.label()))
            .width(STAGE_ROW_WIDTH)
            .into()
    }))
    .spacing(LIST_GAP)
    .into()
}

fn recent_log(progress: &InstallProgress) -> Element<'_, Message> {
    Column::with_children(
        progress
            .log
            .iter()
            .rev()
            .take(VISIBLE_LOG_LINES)
            .map(|line| TextStyle::Caption.text(line).color(MUTED).into()),
    )
    .spacing(LINE_GAP)
    .into()
}
