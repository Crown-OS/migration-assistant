use crate::accent_fill::accent_gradient;
use iced::widget::{Row, column, container, row};
use iced::{Border, Element, Radians};
use migration_theme::TextStyle;
use migration_theme::palette::{FOREGROUND, MUTED, RULE_MARK};
use migration_theme::spacing::{LABEL_GAP, RADIUS_STEP_BAR, STEP_BAR_HEIGHT, STEP_BAR_WIDTH};
use std::f32::consts::FRAC_PI_2;

/// The five steps on the wizard rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WizardStep {
    Welcome,
    ThisPc,
    DiskSpace,
    Review,
    Install,
}

impl WizardStep {
    pub const ALL: [Self; 5] = [
        Self::Welcome,
        Self::ThisPc,
        Self::DiskSpace,
        Self::Review,
        Self::Install,
    ];

    pub const fn number(self) -> usize {
        self as usize + 1
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Welcome => "Welcome",
            Self::ThisPc => "This PC",
            Self::DiskSpace => "Disk space",
            Self::Review => "Review",
            Self::Install => "Install",
        }
    }
}

/// `MA/Step Progress`: "Step N  Label" over five bars, accented up to `current`.
pub fn step_progress<'a, Message: 'a>(current: WizardStep) -> Element<'a, Message> {
    let bars = WizardStep::ALL.into_iter().map(|step| {
        let reached = step <= current;
        container("")
            .width(STEP_BAR_WIDTH)
            .height(STEP_BAR_HEIGHT)
            .style(move |_| container::Style {
                background: Some(if reached {
                    accent_gradient(Radians(FRAC_PI_2), 1.0)
                } else {
                    RULE_MARK.into()
                }),
                border: Border::default().rounded(RADIUS_STEP_BAR),
                ..container::Style::default()
            })
            .into()
    });
    column![
        row![
            TextStyle::Heading
                .text(format!("Step {}", current.number()))
                .color(FOREGROUND),
            TextStyle::Body.text(current.label()).color(MUTED),
        ]
        .spacing(LABEL_GAP),
        Row::with_children(bars).spacing(LABEL_GAP),
    ]
    .spacing(LABEL_GAP)
    .into()
}
