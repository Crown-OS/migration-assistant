//! Drawing the bar, the allowed-range rail and the handle in the Figma style.

use iced::widget::canvas::{Frame, Path, Stroke, gradient::Linear};
use iced::{Color, Point, Rectangle, Size};
use migration_theme::accent;
use migration_theme::palette::{FOREGROUND, GRAY_500, HAIRLINE, RULE};
use migration_theme::spacing::{BORDER_WIDTH, GRIP_GAP};

use crate::geometry::ResizeBounds;
use crate::hatch::Hatch;
use crate::layout::{
    HANDLE_HEIGHT, HANDLE_RADIUS, HANDLE_WIDTH, RAIL_CENTER, RAIL_CURRENT_RADIUS, RAIL_END_RADIUS,
    RAIL_THICKNESS, Scale, bar,
};
use crate::outline::segment;

const HEADROOM_STRIPES: Hatch = Hatch {
    band_width: 2.65,
    color: Color::from_rgba(1.0, 1.0, 1.0, 0.28),
    gap_color: Color::from_rgba(1.0, 1.0, 1.0, 0.04),
};
const INSTALLER_STRIPES: Hatch = Hatch {
    band_width: 1.89,
    color: Color::from_rgba(1.0, 1.0, 1.0, 0.85),
    gap_color: Color::TRANSPARENT,
};
const RAIL_ALPHA: f32 = 0.30;
const RAIL_END_ALPHA: f32 = 0.45;
const SHADOW: Color = Color::from_rgba(240.0 / 255.0, 48.0 / 255.0, 84.0 / 255.0, 0.18);
const SHADOW_OFFSET: f32 = 4.0;
const SHADOW_FALLOFF: [(f32, f32); 10] = [
    (-9.0, 0.032),
    (-7.0, 0.060),
    (-5.0, 0.097),
    (-3.0, 0.133),
    (-1.0, 0.155),
    (1.0, 0.155),
    (3.0, 0.133),
    (5.0, 0.097),
    (7.0, 0.060),
    (9.0, 0.032),
];
const GRIP_SIZE: Size = Size::new(6.0, 1.5);
const GRIP_RADIUS: f32 = 0.75;
const GRIP_LINES: u8 = 3;
const FOCUS_BORDER_WIDTH: f32 = 2.0;

/// Everything that only moves when the bounds change.
pub fn paint_track(frame: &mut Frame, bounds: &ResizeBounds) {
    let width = frame.width();
    let bar = bar(width);
    let scale = Scale::new(*bounds, width);
    let floor_x = scale.floor_x();
    let used_x = scale.used_x().min(floor_x);

    frame.fill(&segment(bar, bar.x, bar.x + bar.width), RULE);
    frame.fill(&segment(bar, bar.x, used_x), GRAY_500);
    HEADROOM_STRIPES.fill(
        frame,
        span(bar, used_x, floor_x),
        &segment(bar, used_x, floor_x),
    );

    let rail = accent().end;
    let ceiling_x = scale.ceiling_x();
    frame.fill(
        &Path::rounded_rectangle(
            Point::new(floor_x, RAIL_CENTER - RAIL_THICKNESS / 2.0),
            Size::new((ceiling_x - floor_x).max(0.0), RAIL_THICKNESS),
            (RAIL_THICKNESS / 2.0).into(),
        ),
        rail.scale_alpha(RAIL_ALPHA),
    );
    for x in [floor_x, ceiling_x] {
        frame.fill(
            &Path::circle(Point::new(x, RAIL_CENTER), RAIL_END_RADIUS),
            rail.scale_alpha(RAIL_END_ALPHA),
        );
    }
}

/// CrownOS's share, the installer slice and the handle at the (animated) divider.
pub fn paint_divider(frame: &mut Frame, bounds: &ResizeBounds, divider_x: f32, focused: bool) {
    let width = frame.width();
    let bar = bar(width);
    let right = bar.x + bar.width;
    let accent = accent();

    frame.fill(
        &segment(bar, divider_x, right),
        Linear::new(Point::new(divider_x, bar.y), Point::new(right, bar.y))
            .add_stop(0.0, accent.start)
            .add_stop(1.0, accent.end),
    );
    if let Some(borrowed_x) = Scale::new(*bounds, width).borrowed_x(right) {
        let left = borrowed_x.max(divider_x);
        INSTALLER_STRIPES.fill(frame, span(bar, left, right), &segment(bar, left, right));
    }

    frame.fill(
        &Path::circle(Point::new(divider_x, RAIL_CENTER), RAIL_CURRENT_RADIUS),
        accent.end,
    );
    paint_handle(frame, divider_x, focused);
}

fn paint_handle(frame: &mut Frame, divider_x: f32, focused: bool) {
    let body = Rectangle::new(
        Point::new(divider_x - HANDLE_WIDTH / 2.0, 0.0),
        Size::new(HANDLE_WIDTH, HANDLE_HEIGHT),
    );
    for (spread, share) in SHADOW_FALLOFF {
        let halo = body.expand(spread);
        let top = (halo.y + SHADOW_OFFSET).max(body.y);
        let bottom = halo.y + halo.height + SHADOW_OFFSET;
        if halo.width <= 0.0 || bottom <= top {
            continue;
        }
        frame.fill(
            &Path::rounded_rectangle(
                Point::new(halo.x, top),
                Size::new(halo.width, bottom - top),
                (HANDLE_RADIUS + spread).max(0.0).into(),
            ),
            SHADOW.scale_alpha(share),
        );
    }
    let shape = Path::rounded_rectangle(body.position(), body.size(), HANDLE_RADIUS.into());
    frame.fill(&shape, FOREGROUND);
    let (border, border_width) = if focused {
        (accent().end, FOCUS_BORDER_WIDTH)
    } else {
        (HAIRLINE, BORDER_WIDTH)
    };
    frame.stroke(
        &shape,
        Stroke::default()
            .with_color(border)
            .with_width(border_width),
    );

    let grip_block =
        f32::from(GRIP_LINES) * GRIP_SIZE.height + f32::from(GRIP_LINES - 1) * GRIP_GAP;
    let top = (HANDLE_HEIGHT - grip_block) / 2.0;
    for line in 0..GRIP_LINES {
        frame.fill(
            &Path::rounded_rectangle(
                Point::new(
                    divider_x - GRIP_SIZE.width / 2.0,
                    top + f32::from(line) * (GRIP_SIZE.height + GRIP_GAP),
                ),
                GRIP_SIZE,
                GRIP_RADIUS.into(),
            ),
            GRAY_500,
        );
    }
}

fn span(bar: Rectangle, left: f32, right: f32) -> Rectangle {
    Rectangle::new(
        Point::new(left, bar.y),
        Size::new((right - left).max(0.0), bar.height),
    )
}
