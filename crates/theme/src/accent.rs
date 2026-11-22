use crate::palette::{GLOW_CRIMSON, GLOW_PINK, GLOW_ROSE};
use iced::Color;
#[cfg(feature = "crownos-config")]
use std::sync::LazyLock;

/// The swappable brand hue: the left-to-right gradient on progress, done badges and
/// CrownOS's share of the disk, plus the brighter tint used for highlighted text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Accent {
    pub highlight: Color,
    pub start: Color,
    pub end: Color,
}

impl Accent {
    pub const FIGMA_PINK: Self = Self {
        highlight: GLOW_PINK,
        start: GLOW_ROSE,
        end: GLOW_CRIMSON,
    };
}

impl Default for Accent {
    fn default() -> Self {
        Self::FIGMA_PINK
    }
}

/// The accent the whole UI paints with.
#[cfg(not(feature = "crownos-config"))]
pub fn accent() -> Accent {
    Accent::FIGMA_PINK
}

/// The accent the whole UI paints with, resolved once per process.
#[cfg(feature = "crownos-config")]
pub fn accent() -> Accent {
    static CURRENT: LazyLock<Accent> = LazyLock::new(accent_from_config);
    *CURRENT
}

/// Reads the accent from `appearance.ron` without ever writing it; the design's own accent
/// when nothing is configured.
#[cfg(feature = "crownos-config")]
pub fn accent_from_config() -> Accent {
    use crownos_config::schema::Appearance;
    if !crownos_config::path_for(Appearance::SECTION).is_file() {
        return Accent::FIGMA_PINK;
    }
    crownos_config::load_strict::<Appearance>(Appearance::SECTION)
        .map(|appearance| accent_for(appearance.accent))
        .unwrap_or_default()
}

/// The gradient CrownOS paints for a named accent; Pink is this design's own gradient.
#[cfg(feature = "crownos-config")]
pub const fn accent_for(accent: crownos_config::schema::AccentColor) -> Accent {
    use crownos_config::schema::AccentColor;
    use iced::color;
    let (start, end) = match accent {
        AccentColor::Pink => return Accent::FIGMA_PINK,
        AccentColor::Purple => (color!(0x8f6dfb), color!(0x6d48e8)),
        AccentColor::Blue => (color!(0x5aa2ff), color!(0x2563eb)),
        AccentColor::Green => (color!(0x4ade80), color!(0x16a34a)),
        AccentColor::Orange => (color!(0xfb923c), color!(0xea580c)),
    };
    Accent {
        highlight: start,
        start,
        end,
    }
}

#[cfg(all(test, feature = "crownos-config"))]
mod tests {
    use super::*;
    use crownos_config::schema::AccentColor;

    #[test]
    fn pink_keeps_the_figma_gradient() {
        assert_eq!(accent_for(AccentColor::Pink), Accent::FIGMA_PINK);
    }

    #[test]
    fn other_accents_follow_the_crownos_gradient_stops() {
        let purple = accent_for(AccentColor::Purple);
        assert_eq!(purple.start.into_rgba8(), [0x8f, 0x6d, 0xfb, 0xff]);
        assert_eq!(purple.end.into_rgba8(), [0x6d, 0x48, 0xe8, 0xff]);
    }
}
