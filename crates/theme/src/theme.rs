use crate::accent::accent;
use crate::palette::{
    ACCENT, ACCENT_FG, BACKGROUND, CARD, DANGER, FOREGROUND, GRAY_500, MUTED, MUTED_STRONG, RULE,
    RULE_MARK, SUCCESS, WARNING,
};
use iced::Color;
use iced::theme::palette::{Background, Extended, Pair, Primary, Secondary};
use iced::theme::{Palette, Theme};
use std::sync::LazyLock;

const NAME: &str = "CrownOS Migration Assistant";
const PRIMARY_HOVER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.85);
const SELECTION_ALPHA: f32 = 0.35;

static THEME: LazyLock<Theme> = LazyLock::new(|| {
    let palette = Palette {
        background: BACKGROUND,
        text: FOREGROUND,
        primary: accent().end,
        success: SUCCESS,
        warning: WARNING,
        danger: DANGER,
    };
    Theme::custom_with_fn(NAME, palette, extend)
});

/// The dark Figma theme; built once, then cheaply cloned.
pub fn theme() -> Theme {
    THEME.clone()
}

pub const fn window_background() -> Color {
    BACKGROUND
}

const fn pair(color: Color, text: Color) -> Pair {
    Pair { color, text }
}

fn extend(palette: Palette) -> Extended {
    let generated = Extended::generate(palette);
    Extended {
        background: Background {
            base: pair(BACKGROUND, FOREGROUND),
            weakest: pair(CARD, FOREGROUND),
            weaker: pair(CARD, FOREGROUND),
            weak: pair(CARD, FOREGROUND),
            neutral: pair(RULE, FOREGROUND),
            strong: pair(RULE, FOREGROUND),
            stronger: pair(RULE_MARK, FOREGROUND),
            strongest: pair(GRAY_500, FOREGROUND),
        },
        primary: Primary {
            base: pair(ACCENT, ACCENT_FG),
            weak: pair(palette.primary.scale_alpha(SELECTION_ALPHA), FOREGROUND),
            strong: pair(PRIMARY_HOVER, ACCENT_FG),
        },
        secondary: Secondary {
            base: pair(CARD, MUTED_STRONG),
            weak: pair(RULE, MUTED),
            strong: pair(RULE_MARK, FOREGROUND),
        },
        is_dark: true,
        ..generated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_button_is_white_on_black_as_drawn() {
        let primary = theme().extended_palette().primary.base;
        assert_eq!(primary, pair(ACCENT, ACCENT_FG));
    }

    #[test]
    fn progress_track_and_window_use_the_dark_tokens() {
        let extended = *theme().extended_palette();
        assert_eq!(extended.background.strong.color, RULE);
        assert_eq!(theme().palette().background, window_background());
    }
}
