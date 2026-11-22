use iced::widget::canvas::path::arc::Elliptical;
use iced::widget::canvas::{
    self, Canvas, Frame, Geometry, LineDash, Path, Program, Stroke, gradient,
};
use iced::{Color, Element, Length, Point, Radians, Rectangle, Renderer, Size, Theme, Vector};
use iced::{color, mouse};
use migration_theme::accent;
use migration_theme::palette::BACKGROUND;
use migration_theme::spacing::{WINDOW_HEIGHT, WINDOW_WIDTH};
use std::f32::consts::TAU;

const HORIZON_CENTER_BELOW_BOTTOM: f32 = 86.4;
const HORIZON_RADII: Vector = Vector::new(634.88, 446.4);
const HORIZON_OPACITY: f32 = 0.38;
const HORIZON_BLUR_SIGMA: f32 = 18.0;
const HORIZON_BLUR_REACH: f32 = 3.0 * HORIZON_BLUR_SIGMA;
const HORIZON_BLUR_PROFILE: [(f32, f32); 6] = [
    (3.0, 0.00),
    (2.0, 0.02),
    (1.5, 0.07),
    (1.0, 0.16),
    (0.5, 0.31),
    (0.0, 0.50),
];
const HORIZON_EDGE: f32 = 0.93;
const HORIZON_RINGS: u16 = 160;
const HORIZON_TAIL: [(f32, Color); 11] = [
    (0.243, color!(0xfb9aac)),
    (0.32, color!(0xcdb8c6)),
    (0.409, color!(0x6cb8d0)),
    (0.442, color!(0x3cafcf)),
    (0.469, color!(0x00a2ca)),
    (0.543, color!(0x0076b2)),
    (0.631, color!(0x003a7f)),
    (0.692, color!(0x111e5e)),
    (0.773, color!(0x0f063c)),
    (0.841, color!(0x0a0721)),
    (HORIZON_EDGE, color!(0x040404, 0.0)),
];
const HORIZON_HIGHLIGHT_OFFSET: f32 = 0.129;

const ARC_CENTER_BELOW_BOTTOM: f32 = 210.0;
const ARCS: [(f32, f32); 2] = [(589.5, 0.07), (429.5, 0.05)];

const RULE_INSET: f32 = 47.5;
const RULE_OPACITY: f32 = 0.05;
const DASH_INSET: f32 = 23.5;
const DASH_OPACITY: f32 = 0.07;
const DASH_PATTERN: [f32; 2] = [4.0, 4.0];
const DASH_MARGIN: f32 = 6.0;
const DASH_STUB: f32 = 2.0;

const STAR_SIZE: f32 = 18.0;
const STAR_INSET_RIGHT: f32 = 57.0;
const STAR_INSET_TOP: f32 = 15.0;
const STAR_PINCH: f32 = 6.375;

fn horizon_stops() -> impl Iterator<Item = (f32, Color)> {
    let current = accent();
    [
        (0.0, current.end),
        (HORIZON_HIGHLIGHT_OFFSET, current.highlight),
    ]
    .into_iter()
    .chain(HORIZON_TAIL)
}

fn mix(from: Color, to: Color, amount: f32) -> Color {
    let blend = |a: f32, b: f32| a + (b - a) * amount;
    Color::from_rgba(
        blend(from.r, to.r),
        blend(from.g, to.g),
        blend(from.b, to.b),
        blend(from.a, to.a),
    )
}

fn horizon_color(offset: f32) -> Color {
    let mut previous = (0.0, accent().end);
    let sampled = horizon_stops()
        .find_map(|stop| {
            if offset <= stop.0 {
                let span = (stop.0 - previous.0).max(f32::EPSILON);
                return Some(mix(previous.1, stop.1, (offset - previous.0) / span));
            }
            previous = stop;
            None
        })
        .unwrap_or(previous.1);
    mix(
        BACKGROUND,
        Color { a: 1.0, ..sampled },
        HORIZON_OPACITY * sampled.a,
    )
}

fn paint_horizon(frame: &mut Frame, size: Size) {
    let center = Point::new(
        size.width / 2.0,
        size.height * (1.0 + HORIZON_CENTER_BELOW_BOTTOM / WINDOW_HEIGHT),
    );
    let radii = Vector::new(
        HORIZON_RADII.x * size.width / WINDOW_WIDTH,
        HORIZON_RADII.y * size.height / WINDOW_HEIGHT,
    );
    for ring in (1..=HORIZON_RINGS).rev() {
        let outer = HORIZON_EDGE * f32::from(ring) / f32::from(HORIZON_RINGS);
        let middle = outer - HORIZON_EDGE / f32::from(HORIZON_RINGS) / 2.0;
        let ellipse = Path::new(|builder| {
            builder.ellipse(Elliptical {
                center,
                radii: radii * outer,
                rotation: Radians(0.0),
                start_angle: Radians(0.0),
                end_angle: Radians(TAU),
            });
        });
        frame.fill(&ellipse, horizon_color(middle));
    }
}

fn paint_horizon_blurred_edge(frame: &mut Frame, size: Size) {
    let top = size.height - HORIZON_BLUR_REACH;
    let fade = HORIZON_BLUR_PROFILE.into_iter().fold(
        gradient::Linear::new(Point::new(0.0, top), Point::new(0.0, size.height)),
        |fade, (sigmas_above_edge, alpha)| {
            fade.add_stop(
                1.0 - sigmas_above_edge * HORIZON_BLUR_SIGMA / HORIZON_BLUR_REACH,
                BACKGROUND.scale_alpha(alpha),
            )
        },
    );
    frame.fill_rectangle(
        Point::new(0.0, top),
        Size::new(size.width, HORIZON_BLUR_REACH),
        fade,
    );
}

fn hairline(opacity: f32) -> Stroke<'static> {
    Stroke::default()
        .with_width(1.0)
        .with_color(Color::WHITE.scale_alpha(opacity))
}

fn paint_arcs(frame: &mut Frame, size: Size) {
    let center = Point::new(size.width / 2.0, size.height + ARC_CENTER_BELOW_BOTTOM);
    for (radius, opacity) in ARCS {
        frame.stroke(&Path::circle(center, radius), hairline(opacity));
    }
}

fn paint_rules(frame: &mut Frame, size: Size) {
    let rule = Color::WHITE.scale_alpha(RULE_OPACITY);
    for x in [RULE_INSET, size.width - RULE_INSET - 1.0] {
        frame.fill_rectangle(Point::new(x, 0.0), Size::new(1.0, size.height), rule);
    }
    for y in [DASH_INSET, size.height - DASH_INSET - 1.0] {
        let dashes = Path::line(
            Point::new(DASH_MARGIN, y),
            Point::new(size.width - DASH_MARGIN, y),
        );
        frame.stroke(
            &dashes,
            Stroke {
                line_dash: LineDash {
                    segments: &DASH_PATTERN,
                    offset: 0,
                },
                ..hairline(DASH_OPACITY)
            },
        );
        let stubs = Path::new(|builder| {
            builder.move_to(Point::new(0.0, y));
            builder.line_to(Point::new(DASH_STUB, y));
            builder.move_to(Point::new(size.width - DASH_STUB, y));
            builder.line_to(Point::new(size.width, y));
        });
        frame.stroke(&stubs, hairline(DASH_OPACITY));
    }
}

fn paint_star(frame: &mut Frame, size: Size) {
    let origin = Vector::new(size.width - STAR_INSET_RIGHT, STAR_INSET_TOP);
    let half = STAR_SIZE / 2.0;
    let near = STAR_PINCH;
    let far = STAR_SIZE - STAR_PINCH;
    let at = |x: f32, y: f32| Point::new(x, y) + origin;
    let star = Path::new(|builder| {
        builder.move_to(at(half, 0.0));
        builder.bezier_curve_to(at(half, near), at(far, half), at(STAR_SIZE, half));
        builder.bezier_curve_to(at(far, half), at(half, far), at(half, STAR_SIZE));
        builder.bezier_curve_to(at(half, far), at(near, half), at(0.0, half));
        builder.bezier_curve_to(at(near, half), at(half, near), at(half, 0.0));
        builder.close();
    });
    frame.fill(&star, Color::WHITE);
}

struct Glow;

impl<Message> Program<Message> for Glow {
    type State = canvas::Cache;

    fn draw(
        &self,
        cache: &canvas::Cache,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        vec![cache.draw(renderer, bounds.size(), |frame| {
            let size = bounds.size();
            frame.fill_rectangle(Point::ORIGIN, size, BACKGROUND);
            paint_horizon(frame, size);
            paint_horizon_blurred_edge(frame, size);
            paint_arcs(frame, size);
            paint_rules(frame, size);
            paint_star(frame, size);
        })]
    }
}

/// The window backdrop: the aurora horizon rising from the bottom edge, the faint arcs and
/// rules, and the star. Tessellated once per window size.
pub fn glow<'a, Message: 'a>() -> Element<'a, Message> {
    Canvas::new(Glow)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
