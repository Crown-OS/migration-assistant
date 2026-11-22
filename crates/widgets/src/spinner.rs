use iced::time::Instant;
use iced::widget::canvas::path::Arc;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, LineCap, Path, Program, Stroke};
use iced::{Element, Point, Radians, Rectangle, Renderer, Theme, mouse, window};
use migration_theme::accent;
use migration_theme::palette::RULE;
use std::f32::consts::{FRAC_PI_2, TAU};

const TURNS_PER_SECOND: f32 = 0.85;
const STROKE_FRACTION: f32 = 0.14;
const TRACK_OPACITY: f32 = 0.55;

#[derive(Default)]
struct Rotation {
    started: Option<Instant>,
    turns: f32,
}

struct Spinner;

impl<Message> Program<Message> for Spinner {
    type State = Rotation;

    fn update(
        &self,
        rotation: &mut Rotation,
        event: &iced::Event,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let iced::Event::Window(window::Event::RedrawRequested(now)) = event else {
            return None;
        };
        let started = *rotation.started.get_or_insert(*now);
        rotation.turns = (now.duration_since(started).as_secs_f32() * TURNS_PER_SECOND).fract();
        Some(canvas::Action::request_redraw())
    }

    fn draw(
        &self,
        rotation: &Rotation,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let diameter = bounds.width.min(bounds.height);
        let line_width = (diameter * STROKE_FRACTION).max(1.0);
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = (diameter - line_width) / 2.0;
        frame.stroke(
            &Path::circle(center, radius),
            Stroke::default()
                .with_width(line_width)
                .with_color(RULE.scale_alpha(TRACK_OPACITY)),
        );
        let start_angle = rotation.turns * TAU;
        let head = Path::new(|builder| {
            builder.arc(Arc {
                center,
                radius,
                start_angle: Radians(start_angle),
                end_angle: Radians(start_angle + FRAC_PI_2),
            });
        });
        frame.stroke(
            &head,
            Stroke::default()
                .with_width(line_width)
                .with_color(accent().end)
                .with_line_cap(LineCap::Round),
        );
        vec![frame.into_geometry()]
    }
}

/// A `size`-pixel spinner that turns on its own while it is on screen.
pub fn spinner<'a, Message: 'a>(size: f32) -> Element<'a, Message> {
    Canvas::new(Spinner).width(size).height(size).into()
}
