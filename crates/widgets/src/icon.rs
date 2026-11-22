use blinc_icons::icons;
use iced::Color;
use iced::widget::svg::{self, Svg};

const STROKE_PIXELS: f32 = 1.666_67;
const LUCIDE_VIEW_BOX: f32 = blinc_icons::VIEW_BOX.2;
const UNTITLED_VIEW_BOX: f32 = 20.0;
const UNTITLED_SMALL_VIEW_BOX: f32 = 18.0;

const HARD_DRIVE: &str = r#"<path d="M2.08333 10H17.9167M5 13.3333H8.33333M7.4725 3.33333H7.47333M7.47333 3.33333H12.5275C13.425 3.33333 13.8742 3.33333 14.27 3.47C14.6203 3.59088 14.9394 3.78814 15.2042 4.0475C15.5029 4.33964 15.7025 4.73841 16.1009 5.53441L16.1058 5.54417L17.9108 9.155C18.0692 9.47 18.1475 9.6275 18.2025 9.7925C18.2525 9.94 18.2875 10.09 18.3092 10.2433C18.3333 10.4158 18.3333 10.5917 18.3333 10.9442V12.6667C18.3333 14.0667 18.3333 14.7667 18.0608 15.3017C17.8212 15.7721 17.4387 16.1545 16.9683 16.3942C16.4333 16.6667 15.7333 16.6667 14.3333 16.6667H5.66667C4.26667 16.6667 3.56667 16.6667 3.03167 16.3942C2.56128 16.1545 2.17885 15.7721 1.93917 15.3017C1.66667 14.7667 1.66667 14.0667 1.66667 12.6667V10.9442C1.66667 10.5925 1.66667 10.4158 1.69083 10.2442C1.7125 10.0908 1.7475 9.94 1.7975 9.79333C1.8525 9.6275 1.93083 9.47 2.08917 9.155L3.89417 5.54417C4.29583 4.74167 4.49667 4.34083 4.79583 4.0475C5.06033 3.78824 5.37912 3.59099 5.72917 3.47C6.12667 3.33333 6.575 3.33333 7.47333 3.33333Z"/>"#;
const REFRESH_CW: &str = r#"<path d="M17.5 8.33333C17.5 8.33333 15.8292 6.05685 14.4718 4.69853C13.1144 3.34022 11.2387 2.5 9.16667 2.5C5.02453 2.5 1.66667 5.85787 1.66667 10C1.66667 14.1422 5.02453 17.5 9.16667 17.5C12.5859 17.5 15.4707 15.2119 16.3735 12.0833M17.5 3.33333V8.33333H12.5"/>"#;
const ALERT_CIRCLE: &str = r#"<path d="M9 6V9M9 12H9.0075M16.5 9C16.5 13.1422 13.1422 16.5 9 16.5C4.85775 16.5 1.5 13.1422 1.5 9C1.5 4.85775 4.85775 1.5 9 1.5C13.1422 1.5 16.5 4.85775 16.5 9Z"/>"#;
const ALERT_TRIANGLE: &str = r#"<path d="M8.99985 6.74999V9.75M8.99985 12.75H9.00735M7.96133 2.91878L1.79264 13.5737C1.45048 14.1647 1.27941 14.4602 1.30469 14.7028C1.32675 14.9143 1.43758 15.1065 1.6096 15.2316C1.80681 15.375 2.14826 15.375 2.83115 15.375H15.1685C15.8514 15.375 16.1928 15.375 16.3901 15.2316C16.562 15.1065 16.6729 14.9143 16.6949 14.7028C16.7202 14.4602 16.5491 14.1647 16.207 13.5737L10.0383 2.91878C9.69743 2.32991 9.52695 2.03547 9.30458 1.93658C9.11055 1.85033 8.88908 1.85033 8.69513 1.93658C8.47268 2.03547 8.3022 2.32991 7.96133 2.91878Z"/>"#;
const INFO_CIRCLE: &str = r#"<path d="M9 12V9M9 6H9.0075M16.5 9C16.5 13.1422 13.1422 16.5 9 16.5C4.85775 16.5 1.5 13.1422 1.5 9C1.5 4.85775 4.85775 1.5 9 1.5C13.1422 1.5 16.5 4.85775 16.5 9Z"/>"#;

/// The line icons drawn in the Figma frames: the Untitled UI originals where the design
/// shows them distinctly, the closest Lucide glyphs elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Info,
    CircleCheck,
    TriangleAlert,
    CircleAlert,
    Check,
    Minus,
    Plus,
    HardDrive,
    Download,
    RefreshCw,
    Package,
}

impl Icon {
    pub const ALL: [Self; 11] = [
        Self::Info,
        Self::CircleCheck,
        Self::TriangleAlert,
        Self::CircleAlert,
        Self::Check,
        Self::Minus,
        Self::Plus,
        Self::HardDrive,
        Self::Download,
        Self::RefreshCw,
        Self::Package,
    ];

    const fn outline(self) -> (&'static str, f32) {
        match self {
            Self::Info => (INFO_CIRCLE, UNTITLED_SMALL_VIEW_BOX),
            Self::CircleCheck => (icons::CIRCLE_CHECK, LUCIDE_VIEW_BOX),
            Self::TriangleAlert => (ALERT_TRIANGLE, UNTITLED_SMALL_VIEW_BOX),
            Self::CircleAlert => (ALERT_CIRCLE, UNTITLED_SMALL_VIEW_BOX),
            Self::Check => (icons::CHECK, LUCIDE_VIEW_BOX),
            Self::Minus => (icons::MINUS, LUCIDE_VIEW_BOX),
            Self::Plus => (icons::PLUS, LUCIDE_VIEW_BOX),
            Self::HardDrive => (HARD_DRIVE, UNTITLED_VIEW_BOX),
            Self::Download => (icons::DOWNLOAD, LUCIDE_VIEW_BOX),
            Self::RefreshCw => (REFRESH_CW, UNTITLED_VIEW_BOX),
            Self::Package => (icons::PACKAGE, LUCIDE_VIEW_BOX),
        }
    }
}

/// `glyph` as a `size`-pixel square stroked in `color`, keeping the design's 1.67 px line
/// at every size.
pub fn icon<'a>(glyph: Icon, size: f32, color: Color) -> Svg<'a> {
    let (path_data, view_box) = glyph.outline();
    let stroke_width = STROKE_PIXELS * view_box / size;
    let markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {view_box} {view_box}" fill="none" stroke="currentColor" stroke-width="{stroke_width}" stroke-linecap="round" stroke-linejoin="round">{path_data}</svg>"#
    );
    Svg::new(svg::Handle::from_memory(markup.into_bytes()))
        .width(size)
        .height(size)
        .opacity(color.a)
        .style(move |_, _| svg::Style {
            color: Some(Color { a: 1.0, ..color }),
        })
}
