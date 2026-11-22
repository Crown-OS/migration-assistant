use iced::Font;
use iced::font::{Family, Weight};
use iced::widget::text::IntoFragment;

use crate::tracked_text::TrackedText;

/// The bundled Inter variable face; every weight comes from its `wght` axis.
pub const INTER: &[u8] = include_bytes!("../fonts/Inter.ttf");

/// The family name stored in [`INTER`], which is what the font database matches on.
pub const FONT: Font = Font {
    family: Family::Name("Inter Variable"),
    ..Font::DEFAULT
};

/// The `MA/*` text styles, plus the two button label styles the footer and presets use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextStyle {
    Title,
    Lead,
    Subheading,
    Heading,
    Body,
    Stat,
    Caption,
    CaptionStrong,
    Button,
    ButtonSmall,
}

impl TextStyle {
    pub const ALL: [Self; 10] = [
        Self::Title,
        Self::Lead,
        Self::Subheading,
        Self::Heading,
        Self::Body,
        Self::Stat,
        Self::Caption,
        Self::CaptionStrong,
        Self::Button,
        Self::ButtonSmall,
    ];

    pub const fn size(self) -> f32 {
        match self {
            Self::Title => 30.0,
            Self::Stat => 24.0,
            Self::Lead | Self::Subheading => 16.0,
            Self::Heading | Self::Body | Self::Button => 14.0,
            Self::Caption | Self::CaptionStrong | Self::ButtonSmall => 12.0,
        }
    }

    pub const fn line_height(self) -> f32 {
        match self {
            Self::Title => 36.0,
            Self::Stat => 32.0,
            Self::Lead | Self::Subheading => 24.0,
            Self::Heading | Self::Body => 20.0,
            Self::Caption | Self::CaptionStrong => 16.0,
            Self::Button => 16.8,
            Self::ButtonSmall => 14.4,
        }
    }

    pub const fn weight(self) -> Weight {
        match self {
            Self::Title | Self::Subheading | Self::Heading | Self::Stat | Self::CaptionStrong => {
                Weight::Semibold
            }
            Self::Lead | Self::Body | Self::Caption | Self::Button | Self::ButtonSmall => {
                Weight::Normal
            }
        }
    }

    /// Tracking in logical pixels.
    pub const fn letter_spacing(self) -> f32 {
        match self {
            Self::Title => -0.75,
            Self::Stat => -0.48,
            Self::Lead | Self::Subheading => -0.176,
            Self::Heading | Self::Body => -0.084,
            Self::Caption | Self::CaptionStrong | Self::Button | Self::ButtonSmall => 0.0,
        }
    }

    pub const fn font(self) -> Font {
        Font {
            weight: self.weight(),
            ..FONT
        }
    }

    pub fn text<'a>(self, content: impl IntoFragment<'a>) -> TrackedText<'a> {
        TrackedText::new(content.into_fragment(), self)
    }
}
