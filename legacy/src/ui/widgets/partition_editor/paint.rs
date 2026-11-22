//! Drawing the bar, the allowed-range rail and the handle in the kit's control style.

use crownuikit::config::theme;
use crownuikit::util::{hairline_border, inflated_pill};
use xilem::masonry::kurbo::{Affine, Line, Point, Rect, Size, Stroke};
use xilem::masonry::peniko::{Brush, Color, Fill, Mix};
use xilem::masonry::vello::Scene;

use super::geometry::{ResizeBounds, Track};

pub const BAR_HEIGHT: f64 = 56.0;
const BAR_RADIUS: f64 = 12.0;
const HANDLE_WIDTH: f64 = 14.0;
const HANDLE_GROWTH: f64 = 4.0;
const HANDLE_OVERHANG: f64 = 8.0;
const HANDLE_SHADOW_SPREAD: f64 = 1.75;
/// Extra pointer slop either side of the handle, so it is easy to grab.
pub const HANDLE_GRAB_SLOP: f64 = 10.0;
const GRIP_LINES: i32 = 3;
const GRIP_SPACING: f64 = 5.0;
const GRIP_HALF_LENGTH: f64 = 3.0;
const GRIP_THICKNESS: f64 = 1.5;
const FOCUS_RING_WIDTH: f64 = 2.0;
const FOCUS_RING_GAP: f64 = 3.0;
const RAIL_GAP: f64 = 12.0;
const RAIL_THICKNESS: f64 = 3.0;
const RAIL_CAP_RADIUS: f64 = 4.0;
const RAIL_ALPHA: f32 = 0.35;
const STRIPE_SPACING: f64 = 9.0;
const STRIPE_WIDTH: f64 = 3.0;
const USED_ALPHA: f32 = 0.55;
const RESERVED_ALPHA: f32 = 0.22;
const INSTALLER_ALPHA: f32 = 0.45;
const INSTALLER_STRIPE_ALPHA: f32 = 0.6;
const DEFAULT_WIDTH: f64 = 560.0;
/// The installer's slice is small against a whole disk; it stays visible all the same.
const MIN_INSTALLER_WIDTH: f64 = 10.0;

/// Horizontal room either side of the bar, so the handle never clips at an end.
const INSET: f64 = (HANDLE_WIDTH + HANDLE_GROWTH) / 2.0 + FOCUS_RING_GAP + FOCUS_RING_WIDTH;

pub const HEIGHT: f64 = 2.0 * (HANDLE_OVERHANG + FOCUS_RING_GAP + FOCUS_RING_WIDTH)
    + BAR_HEIGHT
    + RAIL_GAP
    + 2.0 * RAIL_CAP_RADIUS;

pub const BAR_TOP: f64 = HANDLE_OVERHANG + FOCUS_RING_GAP + FOCUS_RING_WIDTH;

/// What changes from frame to frame.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    /// Animated divider position along the bar, `0.0..=1.0`.
    pub divider: f64,
    /// 0 at rest, 1 while the handle is hovered or dragged.
    pub emphasis: f64,
    pub focused: bool,
}

pub fn width_for(available: f64) -> f64 {
    if available.is_finite() {
        available
    } else {
        DEFAULT_WIDTH
    }
}

pub fn track(size: Size) -> Track {
    Track {
        left: INSET,
        right: size.width - INSET,
    }
}

pub fn over_handle(x: f64, divider_x: f64) -> bool {
    (x - divider_x).abs() <= (HANDLE_WIDTH + HANDLE_GROWTH) / 2.0 + HANDLE_GRAB_SLOP
}

pub fn paint(scene: &mut Scene, size: Size, bounds: &ResizeBounds, look: Look) {
    let track = track(size);
    let bar = Rect::new(track.left, BAR_TOP, track.right, BAR_TOP + BAR_HEIGHT);
    let at = |offset: u64| track.x(bounds.fraction_of(offset));
    let divider_x = track.x(look.divider);
    let floor_x = at(bounds.total.saturating_sub(bounds.max));
    let ceiling_x = at(bounds.total.saturating_sub(bounds.min));

    paint_bar(scene, bar, bounds, divider_x, floor_x, at);
    paint_rail(scene, bar, floor_x, ceiling_x, divider_x);
    paint_handle(scene, bar, divider_x, look);
}

fn paint_bar(
    scene: &mut Scene,
    bar: Rect,
    bounds: &ResizeBounds,
    divider_x: f64,
    floor_x: f64,
    at: impl Fn(u64) -> f64,
) {
    let theme = theme();
    let used_x = at(bounds.used).min(divider_x);
    let borrowed_x = if bounds.borrowed == 0 {
        bar.x1
    } else {
        at(bounds.total.saturating_sub(bounds.borrowed)).min(bar.x1 - MIN_INSTALLER_WIDTH)
    }
    .max(divider_x);
    let pill = bar.to_rounded_rect(BAR_RADIUS);

    scene.push_layer(Mix::Normal, 1.0, Affine::IDENTITY, &pill);
    fill(scene, span(bar, bar.x0, divider_x), theme.control.track);
    fill(
        scene,
        span(bar, bar.x0, used_x),
        theme.text.muted.with_alpha(USED_ALPHA),
    );
    stripes(
        scene,
        span(bar, used_x, floor_x.min(divider_x)),
        theme.text.muted.with_alpha(RESERVED_ALPHA),
    );
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        &Brush::Gradient(theme.accent.horizontal(bar.y0, bar.x0, bar.x1)),
        None,
        &span(bar, divider_x, borrowed_x),
    );
    let installer = span(bar, borrowed_x, bar.x1);
    fill(
        scene,
        installer,
        theme.status.warning.with_alpha(INSTALLER_ALPHA),
    );
    stripes(
        scene,
        installer,
        theme.status.warning.with_alpha(INSTALLER_STRIPE_ALPHA),
    );
    scene.pop_layer();

    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        theme.surface.hairline,
        None,
        &hairline_border(bar, BAR_RADIUS),
    );
}

/// The stretch the handle may travel, so the limits are visible before they are hit.
fn paint_rail(scene: &mut Scene, bar: Rect, floor_x: f64, ceiling_x: f64, divider_x: f64) {
    let theme = theme();
    let y = bar.y1 + RAIL_GAP + RAIL_CAP_RADIUS;
    let rail = theme.accent.end.with_alpha(RAIL_ALPHA);
    scene.stroke(
        &Stroke::new(RAIL_THICKNESS).with_caps(xilem::masonry::kurbo::Cap::Round),
        Affine::IDENTITY,
        rail,
        None,
        &Line::new((floor_x, y), (ceiling_x, y)),
    );
    for x in [floor_x, ceiling_x] {
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            rail,
            None,
            &xilem::masonry::kurbo::Circle::new((x, y), RAIL_CAP_RADIUS),
        );
    }
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        theme.accent.end,
        None,
        &xilem::masonry::kurbo::Circle::new((divider_x, y), RAIL_CAP_RADIUS),
    );
}

fn paint_handle(scene: &mut Scene, bar: Rect, divider_x: f64, look: Look) {
    let theme = theme();
    let width = HANDLE_WIDTH + HANDLE_GROWTH * look.emphasis;
    let height = BAR_HEIGHT + 2.0 * HANDLE_OVERHANG;
    let center = Point::new(divider_x, bar.center().y);
    let body = Rect::from_center_size(center, (width, height));
    let shape = body.to_rounded_rect(width / 2.0);

    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        theme.control.knob_shadow,
        None,
        &inflated_pill(
            center,
            HANDLE_SHADOW_SPREAD * (1.0 + look.emphasis),
            height,
            width,
        ),
    );
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        theme.control.knob,
        None,
        &shape,
    );
    scene.stroke(
        &Stroke::new(1.0),
        Affine::IDENTITY,
        theme.surface.border,
        None,
        &hairline_border(body, width / 2.0),
    );

    let grip = Stroke::new(GRIP_THICKNESS).with_caps(xilem::masonry::kurbo::Cap::Round);
    for line in -(GRIP_LINES / 2)..=GRIP_LINES / 2 {
        let y = center.y + f64::from(line) * GRIP_SPACING;
        scene.stroke(
            &grip,
            Affine::IDENTITY,
            theme.text.icon_muted,
            None,
            &Line::new(
                (center.x - GRIP_HALF_LENGTH, y),
                (center.x + GRIP_HALF_LENGTH, y),
            ),
        );
    }

    if look.focused {
        let ring = body.inflate(FOCUS_RING_GAP, FOCUS_RING_GAP);
        scene.stroke(
            &Stroke::new(FOCUS_RING_WIDTH),
            Affine::IDENTITY,
            theme.accent.end,
            None,
            &ring.to_rounded_rect(ring.width() / 2.0),
        );
    }
}

fn span(bar: Rect, x0: f64, x1: f64) -> Rect {
    Rect::new(x0, bar.y0, x1.max(x0), bar.y1)
}

fn fill(scene: &mut Scene, rect: Rect, color: Color) {
    if rect.width() > 0.0 {
        scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &rect);
    }
}

/// Diagonal hatching: space that is spoken for but not ordinary content.
fn stripes(scene: &mut Scene, rect: Rect, color: Color) {
    if rect.width() < 1.0 {
        return;
    }
    let stroke = Stroke::new(STRIPE_WIDTH);
    scene.push_layer(Mix::Normal, 1.0, Affine::IDENTITY, &rect);
    let mut x = rect.x0 - rect.height();
    while x < rect.x1 {
        scene.stroke(
            &stroke,
            Affine::IDENTITY,
            color,
            None,
            &Line::new((x, rect.y1), (x + rect.height(), rect.y0)),
        );
        x += STRIPE_SPACING;
    }
    scene.pop_layer();
}
