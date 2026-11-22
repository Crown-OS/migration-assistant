use crate::palette::*;
use crate::spacing::{LABEL_GAP, LINE_GAP, RADIUS_CARD, RADIUS_SWATCH, WINDOW_PADDING};
use crate::{FONT, INTER, TextStyle, accent, theme};
use iced::gradient::Linear;
use iced::widget::{Column, Row, column, container, row};
use iced::{Background, Border, Color, Element, Gradient, Length, Radians, Settings, Size};
use iced_test::Simulator;
use std::borrow::Cow;
use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;

const BOARD: Size = Size::new(1024.0, 720.0);
const SWATCH: f32 = 72.0;
const COLUMNS: usize = 8;

fn hex(color: Color) -> String {
    let [red, green, blue, alpha] = color.into_rgba8();
    format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}")
}

fn chip<'a>(fill: Background) -> Element<'a, ()> {
    container("")
        .width(SWATCH)
        .height(SWATCH)
        .style(move |_| container::Style {
            background: Some(fill),
            border: Border {
                color: BORDER_STRONG,
                width: 1.0,
                radius: RADIUS_SWATCH.into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn swatch<'a>(name: &'a str, fill: Background, caption: String) -> Element<'a, ()> {
    column![
        chip(fill),
        TextStyle::CaptionStrong.text(name),
        TextStyle::Caption.text(caption).color(MUTED),
    ]
    .spacing(LINE_GAP)
    .width(SWATCH + 40.0)
    .into()
}

fn swatch_board<'a>() -> Element<'a, ()> {
    let tokens = [
        ("background", BACKGROUND),
        ("card", CARD),
        ("rule", RULE),
        ("rule_mark", RULE_MARK),
        ("border_strong", BORDER_STRONG),
        ("foreground", FOREGROUND),
        ("muted", MUTED),
        ("muted_strong", MUTED_STRONG),
        ("faint", FAINT),
        ("gray_500", GRAY_500),
        ("accent", ACCENT),
        ("accent_fg", ACCENT_FG),
        ("glow_pink", GLOW_PINK),
        ("glow_rose", GLOW_ROSE),
        ("glow_crimson", GLOW_CRIMSON),
        ("sweep_red", SWEEP_RED),
        ("hairline", HAIRLINE),
        ("card_border", CARD_BORDER),
        ("primary_disabled", PRIMARY_DISABLED),
        ("success", SUCCESS),
        ("warning", WARNING),
        ("danger", DANGER),
        ("active_wash", ACTIVE_WASH),
        ("active_badge", ACTIVE_BADGE),
        ("number_badge", NUMBER_BADGE),
        ("tile_orange", TILE_ORANGE),
        ("tile_blue", TILE_BLUE),
        ("tile_magenta", TILE_MAGENTA),
    ];
    let current = accent();
    let gradient = Gradient::Linear(
        Linear::new(Radians(FRAC_PI_2))
            .add_stop(0.0, current.start)
            .add_stop(1.0, current.end),
    );
    let swatches = tokens
        .into_iter()
        .map(|(name, color)| swatch(name, color.into(), hex(color)))
        .chain(std::iter::once(swatch(
            "accent gradient",
            gradient.into(),
            format!("{} → {}", hex(current.start), hex(current.end)),
        )))
        .collect::<Vec<_>>();
    let mut rows = Vec::with_capacity(swatches.len().div_ceil(COLUMNS));
    let mut pending = swatches.into_iter().peekable();
    while pending.peek().is_some() {
        rows.push(
            Row::with_children(pending.by_ref().take(COLUMNS))
                .spacing(LABEL_GAP)
                .into(),
        );
    }
    page(
        Column::with_children(rows)
            .spacing(WINDOW_PADDING / 2.0)
            .into(),
    )
}

fn type_specimen<'a>() -> Element<'a, ()> {
    let lines = TextStyle::ALL.into_iter().map(|style| {
        row![
            TextStyle::Caption
                .text(format!(
                    "{style:?} {}/{} {:?} ls {}",
                    style.size(),
                    style.line_height(),
                    style.weight(),
                    style.letter_spacing()
                ))
                .color(MUTED)
                .width(Length::Fixed(260.0)),
            style.text("Install CrownOS alongside Windows 137 GB"),
        ]
        .spacing(LABEL_GAP)
        .into()
    });
    page(Column::with_children(lines).spacing(LABEL_GAP * 2.0).into())
}

fn page(content: Element<'_, ()>) -> Element<'_, ()> {
    container(content)
        .padding(WINDOW_PADDING)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(BACKGROUND.into()),
            border: Border {
                color: BORDER_STRONG,
                width: 1.0,
                radius: RADIUS_CARD.into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn render_to_png(variant: &str, view: Element<'_, ()>) {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/snapshots/theme");
    for renderer in ["wgpu", "tiny-skia"] {
        let _ = std::fs::remove_file(directory.join(format!("{variant}-{renderer}.png")));
    }
    let settings = Settings {
        fonts: vec![Cow::Borrowed(INTER)],
        default_font: FONT,
        ..Settings::default()
    };
    let mut simulator = Simulator::with_size(settings, BOARD, view);
    let snapshot = simulator.snapshot(&theme()).expect("snapshot renders");
    snapshot
        .matches_image(directory.join(variant))
        .expect("snapshot PNG is written");
}

#[test]
fn swatch_board_renders() {
    render_to_png("swatches", swatch_board());
}

#[test]
fn type_specimen_renders() {
    render_to_png("typography", type_specimen());
}
