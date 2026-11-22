//! Where parley breaks a paragraph, so the design can wrap at exactly the same words.

use crownuikit::util::{INTER, inter_font};
use xilem::masonry::core::{BrushIndex, StyleProperty, StyleSet};
use xilem::masonry::parley::{FontContext, Layout, LayoutContext};
use xilem::masonry::theme::default_text_styles;

/// Every text size the screens use.
const SIZES: [f32; 6] = [12.0, 13.0, 14.0, 15.0, 21.0, 30.0];

pub struct LineBreaker {
    fonts: FontContext,
    layouts: LayoutContext<BrushIndex>,
}

impl LineBreaker {
    pub fn new() -> Self {
        let mut fonts = FontContext::new();
        fonts.collection.register_fonts(inter_font(), None);
        Self {
            fonts,
            layouts: LayoutContext::new(),
        }
    }

    /// The lines `text` wraps into at `width`, for each candidate size.
    pub fn lines(&mut self, text: &str, width: f64) -> Vec<(f32, Vec<String>)> {
        SIZES
            .into_iter()
            .map(|size| (size, self.lines_at(text, width, size)))
            .collect()
    }

    fn lines_at(&mut self, text: &str, width: f64, size: f32) -> Vec<String> {
        let mut styles = StyleSet::new(size);
        default_text_styles(&mut styles);
        styles.insert(StyleProperty::FontStack(INTER));
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, text, 1.0, true);
        for property in styles.inner().values() {
            builder.push_default(property.to_owned());
        }
        let mut layout: Layout<BrushIndex> = builder.build(text);
        layout.break_all_lines(Some(width as f32));
        layout
            .lines()
            .map(|line| text.get(line.text_range()).unwrap_or_default().to_owned())
            .collect()
    }
}
