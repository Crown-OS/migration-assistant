//! Slices of the bar traced along the bar's own rounded outline, so a slice that reaches
//! into a rounded end follows that end however narrow it is.

use iced::widget::canvas::{Path, path::Builder};
use iced::{Point, Rectangle, Vector};
use std::f32::consts::PI;

use crate::layout::BAR_RADIUS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Top,
    Bottom,
}

struct Outline {
    bar: Rectangle,
    radius: f32,
    near: f32,
    far: f32,
}

impl Outline {
    fn new(bar: Rectangle) -> Self {
        let radius = BAR_RADIUS.min(bar.width / 2.0).min(bar.height / 2.0);
        Self {
            bar,
            radius,
            near: bar.x + radius,
            far: bar.x + bar.width - radius,
        }
    }

    fn center(&self, x: f32, edge: Edge) -> Point {
        let y = match edge {
            Edge::Top => self.bar.y + self.radius,
            Edge::Bottom => self.bar.y + self.bar.height - self.radius,
        };
        Point::new(x.clamp(self.near, self.far), y)
    }

    fn point(&self, x: f32, edge: Edge) -> Point {
        let center = self.center(x, edge);
        let rise = (self.radius.powi(2) - (x - center.x).powi(2))
            .max(0.0)
            .sqrt();
        match edge {
            Edge::Top => Point::new(x, center.y - rise),
            Edge::Bottom => Point::new(x, center.y + rise),
        }
    }

    fn trace(&self, builder: &mut Builder, from: f32, to: f32, edge: Edge) {
        let (low, high) = (from.min(to), from.max(to));
        let mut stops = [
            from,
            self.near.clamp(low, high),
            self.far.clamp(low, high),
            to,
        ];
        if from > to {
            stops[1..3].reverse();
        }
        for pair in stops.windows(2) {
            self.piece(builder, pair[0], pair[1], edge);
        }
    }

    fn piece(&self, builder: &mut Builder, from: f32, to: f32, edge: Edge) {
        if from == to {
            return;
        }
        let middle = (from + to) / 2.0;
        if (self.near..=self.far).contains(&middle) {
            builder.line_to(self.point(to, edge));
            return;
        }
        let center = self.center(middle, edge);
        let angle_of = |point: Point| (point.y - center.y).atan2(point.x - center.x);
        let start = angle_of(self.point(from, edge));
        let sweep = (angle_of(self.point(to, edge)) - start + PI).rem_euclid(2.0 * PI) - PI;
        arc(builder, center, self.radius, start, sweep);
    }
}

fn arc(builder: &mut Builder, center: Point, radius: f32, start: f32, sweep: f32) {
    let end = start + sweep;
    let handle = 4.0 / 3.0 * (sweep / 4.0).tan() * radius;
    let on_circle = |angle: f32| center + Vector::new(angle.cos(), angle.sin()) * radius;
    let tangent = |angle: f32| Vector::new(-angle.sin(), angle.cos()) * handle;
    builder.bezier_curve_to(
        on_circle(start) + tangent(start),
        on_circle(end) - tangent(end),
        on_circle(end),
    );
}

/// The part of `bar` between `left` and `right`, inside the bar's rounded outline.
pub fn segment(bar: Rectangle, left: f32, right: f32) -> Path {
    let outline = Outline::new(bar);
    let left = left.max(bar.x);
    let right = right.min(bar.x + bar.width);
    Path::new(|builder| {
        if right <= left {
            return;
        }
        builder.move_to(outline.point(left, Edge::Top));
        outline.trace(builder, left, right, Edge::Top);
        builder.line_to(outline.point(right, Edge::Bottom));
        outline.trace(builder, right, left, Edge::Bottom);
        builder.close();
    })
}
