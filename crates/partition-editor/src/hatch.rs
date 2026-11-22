//! Diagonal "/" hatching drawn as hard-edged linear gradients, so any path shape clips it.

use iced::widget::canvas::{Frame, Path, gradient::Linear};
use iced::{Color, Point, Rectangle, Vector};

const MARGIN: f32 = 1.0 / 12.0;
const BANDS_PER_FILL: usize = 2;
const EDGE: f32 = 0.002;

#[derive(Debug, Clone, Copy)]
pub struct Hatch {
    pub band_width: f32,
    pub color: Color,
    pub gap_color: Color,
}

impl Hatch {
    pub fn fill(&self, frame: &mut Frame, area: Rectangle, shape: &Path) {
        let diagonal = area.width.hypot(area.height);
        if area.width < 1.0 || diagonal <= 0.0 {
            return;
        }
        let length = 2.0 * area.width * area.height / diagonal;
        let direction = Vector::new(area.height, area.width) * (length / (2.0 * diagonal));
        let (start, end) = (area.center() - direction, area.center() + direction);
        let covered = length * (1.0 - 2.0 * MARGIN);
        let band_count = (covered / self.band_width).round().max(1.0) as usize;
        let band = (1.0 - 2.0 * MARGIN) / band_count as f32;
        for (first_band, color) in [(0, self.color), (1, self.gap_color)] {
            if color.a <= 0.0 {
                continue;
            }
            let offsets: Vec<f32> = (first_band..band_count)
                .step_by(2)
                .map(|index| MARGIN + index as f32 * band)
                .collect();
            for chunk in offsets.chunks(BANDS_PER_FILL) {
                frame.fill(shape, bands(start, end, chunk, band, color));
            }
        }
    }
}

fn bands(start: Point, end: Point, offsets: &[f32], band: f32, color: Color) -> Linear {
    let clear = Color { a: 0.0, ..color };
    offsets
        .iter()
        .fold(Linear::new(start, end), |gradient, &offset| {
            gradient
                .add_stop(offset, clear)
                .add_stop(offset + EDGE, color)
                .add_stop(offset + band - EDGE, color)
                .add_stop(offset + band, clear)
        })
}
