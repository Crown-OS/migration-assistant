//! The two sides of the divider, named and sized, updating live as it moves.

use std::f32::consts::FRAC_PI_2;

use iced::alignment::Horizontal;
use iced::widget::{column, row, space};
use iced::{Alignment, Element, Radians};
use migration_app::Machine;
use migration_theme::TextStyle;
use migration_theme::palette::{FOREGROUND, GRAY_500, MUTED};
use migration_theme::spacing::LINE_GAP;
use migration_util::bytes::format_bytes;
use migration_widgets::accent_gradient;

use super::legend::named_swatch;
use crate::message::Message;

pub fn view<'a>(machine: &Machine, allocation: u64, os_name: &'a str) -> Element<'a, Message> {
    let host_keeps = machine.host.size.saturating_sub(allocation);
    let host_used = machine.host_used();
    row![
        side(
            named_swatch(GRAY_500, os_name),
            host_keeps,
            format!(
                "{} in use · {} free",
                format_bytes(host_used),
                format_bytes(host_keeps.saturating_sub(host_used))
            ),
            Horizontal::Left,
        ),
        space::horizontal(),
        side(
            named_swatch(accent_gradient(Radians(FRAC_PI_2), 1.0), "CrownOS"),
            allocation,
            format!(
                "{} to {} possible",
                format_bytes(machine.min_allocation()),
                format_bytes(machine.max_allocation())
            ),
            Horizontal::Right,
        ),
    ]
    .align_y(Alignment::End)
    .into()
}

fn side<'a>(
    name: Element<'a, Message>,
    bytes: u64,
    detail: String,
    alignment: Horizontal,
) -> Element<'a, Message> {
    column![
        name,
        TextStyle::Stat.text(format_bytes(bytes)).color(FOREGROUND),
        TextStyle::Caption.text(detail).color(MUTED),
    ]
    .spacing(LINE_GAP)
    .align_x(alignment)
    .into()
}
