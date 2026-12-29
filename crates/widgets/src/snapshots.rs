use crate::chrome::{FooterAction, footer, frame, glow, page};
use crate::{
    ButtonKind, Icon, StageState, StepDirection, Tone, Validity, WizardStep, accent_gradient,
    button, callout, change_row, icon, legend_entry, size_stepper, stage_row, step_progress,
};
use iced::widget::{Row, column, container};
use iced::{Element, Length, Radians, Settings, Size};
use iced_test::Simulator;
use migration_theme::palette::{BACKGROUND, GRAY_500, MUTED_STRONG};
use migration_theme::spacing::{BODY_GAP, LIST_GAP, WINDOW_MIN_HEIGHT, WINDOW_MIN_WIDTH};
use migration_theme::{FONT, INTER, theme};
use std::borrow::Cow;
use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;

const MARGIN: f32 = 24.0;
const WINDOW: Size = Size::new(1024.0, 720.0);
const MINIMUM_WINDOW: Size = Size::new(WINDOW_MIN_WIDTH, WINDOW_MIN_HEIGHT);

fn on_background(content: Element<'_, ()>) -> Element<'_, ()> {
    container(content)
        .padding(MARGIN)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(BACKGROUND.into()),
            ..container::Style::default()
        })
        .into()
}

fn render(variant: &str, size: Size, view: Element<'_, ()>) {
    let directory =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/snapshots/widgets");
    let outputs =
        ["wgpu", "tiny-skia"].map(|renderer| directory.join(format!("{variant}-{renderer}.png")));
    for path in &outputs {
        if let Err(error) = std::fs::remove_file(path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            panic!("cannot refresh {}: {error}", path.display());
        }
    }
    let settings = Settings {
        fonts: vec![Cow::Borrowed(INTER)],
        default_font: FONT,
        ..Settings::default()
    };
    let mut simulator = Simulator::with_size(settings, size, view);
    let result = simulator
        .snapshot(&theme())
        .and_then(|snapshot| snapshot.matches_image(directory.join(variant)));
    assert!(
        matches!(result, Ok(true)),
        "cannot render {variant}: {result:?}"
    );
    assert_eq!(
        outputs.iter().filter(|path| path.is_file()).count(),
        1,
        "expected one PNG for {variant}"
    );
}

fn component(variant: &str, width: f32, height: f32, view: Element<'_, ()>) {
    render(
        variant,
        Size::new(width + 2.0 * MARGIN, height + 2.0 * MARGIN),
        on_background(view),
    );
}

fn sample_footer<'a>(step: WizardStep, enabled: bool) -> Element<'a, ()> {
    let on_press = enabled.then_some(());
    footer(
        step,
        FooterAction::new("Back", on_press),
        FooterAction::new("Continue", on_press),
    )
}

fn sample_page<'a>() -> Element<'a, ()> {
    page(
        "Ready to make these changes",
        "Nothing has been changed yet. This is the last chance to stop.",
        column![
            change_row(1, "Shrink Windows from 476 GB to 339 GB, freeing 137 GB."),
            change_row(
                2,
                "Create a temporary 1.2 GB partition to install from, and remove it afterwards."
            ),
            change_row(3, "Leave 136 GB for CrownOS itself."),
            callout(
                Tone::Warning,
                "Back up anything you cannot lose before continuing"
            )
            .body(
                "Resizing a drive is safe in normal use and the running system does the work \
                 itself, but it is still a change to the drive holding your files."
            ),
        ]
        .spacing(LIST_GAP),
    )
}

#[test]
fn step_progress_renders_every_step() {
    for step in WizardStep::ALL {
        component(
            &format!("step-progress-{}", step.number()),
            352.0,
            32.0,
            step_progress(step),
        );
    }
}

#[test]
fn callout_renders_every_tone() {
    for tone in Tone::ALL {
        component(
            &format!("callout-{tone:?}").to_lowercase(),
            560.0,
            78.0,
            callout(tone, "Title").body("Body").into(),
        );
    }
    component(
        "callout-title-only",
        560.0,
        54.0,
        callout(
            Tone::Neutral,
            "The striped end holds the installer for now. CrownOS gets it back after setup.",
        )
        .into(),
    );
}

#[test]
fn rows_render_every_state() {
    for state in StageState::ALL {
        component(
            &format!("stage-row-{state:?}").to_lowercase(),
            420.0,
            70.0,
            stage_row(state, 4, "Stage").into(),
        );
    }
    component("change-row", 560.0, 50.0, change_row(1, "Change"));
    component(
        "legend-entry",
        72.0,
        34.0,
        legend_entry(
            accent_gradient(Radians(FRAC_PI_2), 1.0),
            "CrownOS",
            "136 GB",
        ),
    );
    component(
        "legend-entry-gray",
        72.0,
        34.0,
        legend_entry(GRAY_500, "Windows", "339 GB"),
    );
}

#[test]
fn size_stepper_renders_both_states() {
    for (variant, validity, value) in [
        ("size-stepper-default", Validity::Valid, "137"),
        ("size-stepper-invalid", Validity::Invalid, "9000"),
    ] {
        component(
            variant,
            185.0,
            34.0,
            size_stepper(value, validity, |_| (), (), |_: StepDirection| ()),
        );
    }
}

#[test]
fn buttons_render_every_kind_and_state() {
    for kind in ButtonKind::ALL {
        for (state, on_press) in [("enabled", Some(())), ("disabled", None)] {
            component(
                &format!("button-{kind:?}-{state}").to_lowercase(),
                180.0,
                34.0,
                button("Recommended", kind).on_press_maybe(on_press).into(),
            );
        }
    }
    let icons = Icon::ALL
        .into_iter()
        .map(|glyph| icon(glyph, 18.0, MUTED_STRONG).into());
    component(
        "icons",
        11.0 * 18.0 + 10.0 * BODY_GAP,
        18.0,
        Row::with_children(icons).spacing(BODY_GAP).into(),
    );
}

#[test]
fn chrome_renders_at_both_window_sizes() {
    render("glow", WINDOW, glow());
    for (variant, enabled) in [("footer-enabled", true), ("footer-disabled", false)] {
        component(
            variant,
            926.0,
            34.0,
            sample_footer(WizardStep::Review, enabled),
        );
    }
    component("page", 926.0, 520.0, sample_page());
    render(
        "frame",
        WINDOW,
        frame(sample_page(), sample_footer(WizardStep::Review, true)),
    );
    render(
        "frame-minimum",
        MINIMUM_WINDOW,
        frame(sample_page(), sample_footer(WizardStep::Welcome, false)),
    );
}
