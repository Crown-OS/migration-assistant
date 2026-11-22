use std::sync::Arc;

use iced::advanced::graphics::text::cosmic_text::{Buffer, Metrics, Shaping, Wrap};
use iced::advanced::graphics::text::{self as graphics_text, Raw, Version, font_system};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Renderer, Widget, mouse, renderer};
use iced::alignment::Vertical;
use iced::widget::text::Fragment;
use iced::{Color, Element, Length, Point, Rectangle, Size};

use crate::typography::TextStyle;

const WRAP_TOLERANCE: f32 = 0.5;

/// A run of text in one of the `MA/*` styles, kerned and tracked the way Figma draws it.
pub struct TrackedText<'a> {
    content: Fragment<'a>,
    style: TextStyle,
    color: Option<Color>,
    width: Length,
    height: Length,
    align_y: Vertical,
}

impl<'a> TrackedText<'a> {
    pub(crate) fn new(content: Fragment<'a>, style: TextStyle) -> Self {
        Self {
            content,
            style,
            color: None,
            width: Length::Shrink,
            height: Length::Shrink,
            align_y: Vertical::Top,
        }
    }

    #[must_use]
    pub fn color(mut self, color: impl Into<Color>) -> Self {
        self.color = Some(color.into());
        self
    }

    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    #[must_use]
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    #[must_use]
    pub fn align_y(mut self, align_y: impl Into<Vertical>) -> Self {
        self.align_y = align_y.into();
        self
    }
}

#[derive(Default)]
struct Shaped {
    buffer: Option<Arc<Buffer>>,
    content: String,
    max_width: f32,
    fonts: Version,
    size: Size,
}

impl Shaped {
    fn reshape(&mut self, content: &str, style: TextStyle, max_width: f32) -> Size {
        let Ok(mut fonts) = font_system().write() else {
            return self.size;
        };
        let fonts_version = fonts.version();
        let unchanged = self.buffer.is_some()
            && self.content == content
            && self.max_width == max_width
            && self.fonts == fonts_version;
        if unchanged {
            return self.size;
        }
        let raw_fonts = fonts.raw();
        let mut buffer = Buffer::new(raw_fonts, Metrics::new(style.size(), style.line_height()));
        buffer.set_size(raw_fonts, Some(max_width + WRAP_TOLERANCE), None);
        buffer.set_wrap(raw_fonts, Wrap::Word);
        let attributes = graphics_text::to_attributes(style.font())
            .letter_spacing(style.letter_spacing() / style.size());
        buffer.set_text(raw_fonts, content, &attributes, Shaping::Advanced, None);
        self.size = graphics_text::measure(&buffer).0;
        self.buffer = Some(Arc::new(buffer));
        content.clone_into(&mut self.content);
        self.max_width = max_width;
        self.fonts = fonts_version;
        self.size
    }
}

impl<Message, Theme, TextRenderer> Widget<Message, Theme, TextRenderer> for TrackedText<'_>
where
    TextRenderer: Renderer + graphics_text::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Shaped>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Shaped::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        _renderer: &TextRenderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let shaped = tree.state.downcast_mut::<Shaped>();
        layout::sized(limits, self.width, self.height, |limits| {
            shaped.reshape(&self.content, self.style, limits.max().width)
        })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut TextRenderer,
        _theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let shaped = tree.state.downcast_ref::<Shaped>();
        let Some(buffer) = &shaped.buffer else {
            return;
        };
        let bounds = layout.bounds();
        let top = match self.align_y {
            Vertical::Top => bounds.y,
            Vertical::Center => bounds.center_y() - shaped.size.height / 2.0,
            Vertical::Bottom => bounds.y + bounds.height - shaped.size.height,
        };
        renderer.fill_raw(Raw {
            buffer: Arc::downgrade(buffer),
            position: Point::new(bounds.x, top),
            color: self.color.unwrap_or(defaults.text_color),
            clip_bounds: *viewport,
        });
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &TextRenderer,
        operation: &mut dyn Operation,
    ) {
        operation.text(None, layout.bounds(), &self.content);
    }
}

impl<'a, Message, Theme, TextRenderer> From<TrackedText<'a>>
    for Element<'a, Message, Theme, TextRenderer>
where
    TextRenderer: Renderer + graphics_text::Renderer + 'a,
{
    fn from(text: TrackedText<'a>) -> Self {
        Element::new(text)
    }
}
