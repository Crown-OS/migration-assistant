//! Colour tokens from the Figma "Migration Assistant" page.

use iced::{Color, color};

pub const BACKGROUND: Color = color!(0x040404);
pub const CARD: Color = color!(0x141414);
pub const RULE: Color = color!(0x1a1a1a);
pub const RULE_MARK: Color = color!(0x5c5c5c);
pub const BORDER_STRONG: Color = color!(0xffffff, 0x1f as f32 / 255.0);

pub const FOREGROUND: Color = color!(0xffffff);
pub const MUTED: Color = color!(0xaaaaaa);
pub const MUTED_STRONG: Color = color!(0xffffff, 0xbf as f32 / 255.0);
pub const FAINT: Color = color!(0xaaaaaa, 0x80 as f32 / 255.0);
pub const GRAY_500: Color = color!(0x737373);

pub const ACCENT: Color = color!(0xffffff);
pub const ACCENT_FG: Color = color!(0x040404);

pub const GLOW_PINK: Color = color!(0xfe4e72);
pub const GLOW_ROSE: Color = color!(0xea1e58);
pub const GLOW_CRIMSON: Color = color!(0xdf004d);
pub const SWEEP_RED: Color = color!(0xff3029);

pub const HAIRLINE: Color = color!(0xffffff, 0x03 as f32 / 255.0);
pub const CARD_BORDER: Color = color!(0xffffff, 0x0d as f32 / 255.0);
pub const BORDER_STRONG_ON_CARD: Color = color!(0x313131);
pub const CARD_BORDER_ON_CARD: Color = color!(0x202020);
pub const HAIRLINE_ON_CARD: Color = color!(0x151515);
pub const PRIMARY_DISABLED: Color = color!(0xffffff, 0x0e as f32 / 255.0);

pub const SUCCESS: Color = GLOW_CRIMSON;
pub const WARNING: Color = color!(0xfe7b02);
pub const DANGER: Color = SWEEP_RED;

pub const ACTIVE_WASH: Color = color!(0xdf004d, 0x12 as f32 / 255.0);
pub const ACTIVE_BADGE: Color = color!(0xdf004d, 0x1f as f32 / 255.0);
pub const NUMBER_BADGE: Color = color!(0xdf004d, 0x3d as f32 / 255.0);

pub const TILE_ORANGE: Color = color!(0xfe7b02);
pub const TILE_BLUE: Color = color!(0x82bcff);
pub const TILE_MAGENTA: Color = color!(0xff66f4);

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(color: Color) -> String {
        let [red, green, blue, alpha] = color.into_rgba8();
        match alpha {
            0xff => format!("#{red:02x}{green:02x}{blue:02x}"),
            _ => format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}"),
        }
    }

    #[test]
    fn tokens_round_trip_to_the_contract_hex_values() {
        let tokens = [
            (BACKGROUND, "#040404"),
            (CARD, "#141414"),
            (RULE, "#1a1a1a"),
            (RULE_MARK, "#5c5c5c"),
            (BORDER_STRONG, "#ffffff1f"),
            (FOREGROUND, "#ffffff"),
            (MUTED, "#aaaaaa"),
            (MUTED_STRONG, "#ffffffbf"),
            (FAINT, "#aaaaaa80"),
            (GRAY_500, "#737373"),
            (ACCENT, "#ffffff"),
            (ACCENT_FG, "#040404"),
            (WARNING, "#fe7b02"),
            (GLOW_PINK, "#fe4e72"),
            (GLOW_ROSE, "#ea1e58"),
            (GLOW_CRIMSON, "#df004d"),
            (SWEEP_RED, "#ff3029"),
            (HAIRLINE, "#ffffff03"),
            (BORDER_STRONG_ON_CARD, "#313131"),
            (CARD_BORDER_ON_CARD, "#202020"),
            (HAIRLINE_ON_CARD, "#151515"),
            (ACTIVE_WASH, "#df004d12"),
            (ACTIVE_BADGE, "#df004d1f"),
            (NUMBER_BADGE, "#df004d3d"),
        ];
        for (token, expected) in tokens {
            assert_eq!(hex(token), expected);
        }
    }
}
