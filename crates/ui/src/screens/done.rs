use std::f32::consts::FRAC_PI_2;

use iced::widget::{column, container, row};
use iced::{Alignment, Element, Radians};
use migration_theme::TextStyle;
use migration_theme::palette::{ACTIVE_BADGE, FOREGROUND, MUTED};
use migration_theme::spacing::{BODY_GAP, CARD_GAP, LINE_GAP};
use migration_util::bytes::format_bytes;
use migration_widgets::chrome::page;
use migration_widgets::{Icon, Tone, accent_gradient, callout, icon};

use super::surface::filled;
use crate::layout::{HALO_SIZE, SUCCESS_BADGE_SIZE, SUCCESS_CHECK_SIZE};
use crate::message::Message;
use crate::state::AppState;

pub fn view<P>(state: &AppState<P>) -> Element<'_, Message> {
    let os = &state.os_name;
    let detail = state.success.as_ref().map_or_else(String::new, |success| {
        format!(
            "{} was set aside for CrownOS, and the installer was copied to {}.",
            format_bytes(success.allocated_bytes),
            success.staged_to,
        )
    });
    page(
        "Restart to finish installing CrownOS",
        "Everything is ready. The next restart starts the CrownOS installer.",
        column![
            row![
                success_badge(),
                column![
                    TextStyle::Subheading
                        .text("This PC is ready to restart")
                        .color(FOREGROUND),
                    TextStyle::Body.text(detail).color(MUTED),
                ]
                .spacing(LINE_GAP),
            ]
            .spacing(CARD_GAP)
            .align_y(Alignment::Center),
            callout(Tone::Success, "When you restart").body(format!(
                "The CrownOS installer starts automatically and finishes the install. It will ask \
                 you for a username and password then. Afterwards you can choose between CrownOS \
                 and {os} every time this PC starts."
            )),
            TextStyle::Body
                .text("Not restarting now? Nothing is lost. The installer runs once, on the next restart.")
                .color(MUTED),
        ]
        .spacing(BODY_GAP),
    )
}

fn success_badge<'a>() -> Element<'a, Message> {
    container(
        container(icon(Icon::Check, SUCCESS_CHECK_SIZE, FOREGROUND))
            .center(SUCCESS_BADGE_SIZE)
            .style(|_| {
                filled(
                    accent_gradient(Radians(FRAC_PI_2), 1.0),
                    SUCCESS_BADGE_SIZE / 2.0,
                )
            }),
    )
    .center(HALO_SIZE)
    .style(|_| filled(ACTIVE_BADGE, HALO_SIZE / 2.0))
    .into()
}
